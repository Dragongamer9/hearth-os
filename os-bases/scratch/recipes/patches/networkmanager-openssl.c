/* SPDX-License-Identifier: LGPL-2.1-or-later */
/*
 * NetworkManager's look at certificates with OpenSSL (Hearth from scratch has it already; NetworkManager itself knows NSS and
 * GnuTLS). Put in place of nm-crypto-null.c by recipes/patches/networkmanager.sh. It only says whether a file is a
 * certificate or a key that opens with its password; the signing in itself is wpa_supplicant's.
 */

#include "libnm-glib-aux/nm-default-glib-i18n-lib.h"

#include "nm-crypto-impl.h"

#include "libnm-glib-aux/nm-secret-utils.h"

#include <openssl/bio.h>
#include <openssl/err.h>
#include <openssl/evp.h>
#include <openssl/pem.h>
#include <openssl/pkcs12.h>
#include <openssl/rand.h>
#include <openssl/x509.h>

static gboolean
_no(GError **error, int code, const char *what)
{
    g_set_error(error, _NM_CRYPTO_ERROR, code, "%s", what);
    ERR_clear_error();
    return FALSE;
}

gboolean
_nm_crypto_init(GError **error)
{
    return TRUE;
}

static const EVP_CIPHER *
_cipher(NMCryptoCipherType cipher)
{
    switch (cipher) {
    case NM_CRYPTO_CIPHER_DES_EDE3_CBC:
        return EVP_des_ede3_cbc();
    case NM_CRYPTO_CIPHER_AES_128_CBC:
        return EVP_aes_128_cbc();
    case NM_CRYPTO_CIPHER_AES_192_CBC:
        return EVP_aes_192_cbc();
    case NM_CRYPTO_CIPHER_AES_256_CBC:
        return EVP_aes_256_cbc();
    default:
        /* single DES: nobody should have a key like that any more */
        return NULL;
    }
}

static guint8 *
_crypt(int                encrypt,
       NMCryptoCipherType cipher,
       const guint8      *data,
       gsize              data_len,
       const guint8      *iv,
       gsize              iv_len,
       const guint8      *key,
       gsize              key_len,
       gsize             *out_len,
       GError           **error)
{
    const EVP_CIPHER *c = _cipher(cipher);
    EVP_CIPHER_CTX   *ctx;
    guint8           *out;
    int               n = 0, last = 0;

    if (!c || data_len > G_MAXINT - 64 || (int) key_len != EVP_CIPHER_get_key_length(c)
        || (int) iv_len < EVP_CIPHER_get_iv_length(c)) {
        _no(error, _NM_CRYPTO_ERROR_INVALID_DATA, _("Unsupported key cipher for decryption"));
        return NULL;
    }
    ctx = EVP_CIPHER_CTX_new();
    out = g_malloc0(data_len + 64);
    if (!ctx || EVP_CipherInit_ex(ctx, c, NULL, key, iv, encrypt) != 1
        || EVP_CipherUpdate(ctx, out, &n, data, (int) data_len) != 1
        || EVP_CipherFinal_ex(ctx, out + n, &last) != 1) {
        EVP_CIPHER_CTX_free(ctx);
        OPENSSL_cleanse(out, data_len + 64);
        g_free(out);
        _no(error, _NM_CRYPTO_ERROR_DECRYPTION_FAILED, _("Failed to decrypt the private key"));
        return NULL;
    }
    EVP_CIPHER_CTX_free(ctx);
    *out_len = n + last;
    return out;
}

guint8 *
_nmtst_crypto_decrypt(NMCryptoCipherType cipher,
                      const guint8      *data,
                      gsize              data_len,
                      const guint8      *iv,
                      gsize              iv_len,
                      const guint8      *key,
                      gsize              key_len,
                      gsize             *out_len,
                      GError           **error)
{
    return _crypt(0, cipher, data, data_len, iv, iv_len, key, key_len, out_len, error);
}

guint8 *
_nmtst_crypto_encrypt(NMCryptoCipherType cipher,
                      const guint8      *data,
                      gsize              data_len,
                      const guint8      *iv,
                      gsize              iv_len,
                      const guint8      *key,
                      gsize              key_len,
                      gsize             *out_len,
                      GError           **error)
{
    return _crypt(1, cipher, data, data_len, iv, iv_len, key, key_len, out_len, error);
}

gboolean
_nm_crypto_verify_x509(const guint8 *data, gsize len, GError **error)
{
    const unsigned char *p = data;
    X509                *x;
    BIO                 *b;

    if (len > G_MAXINT)
        return _no(error, _NM_CRYPTO_ERROR_INVALID_DATA, _("Couldn't decode certificate"));
    x = d2i_X509(NULL, &p, (long) len);
    if (!x) {
        b = BIO_new_mem_buf(data, (int) len);
        x = b ? PEM_read_bio_X509(b, NULL, NULL, (void *) "") : NULL;
        BIO_free(b);
    }
    if (!x)
        return _no(error, _NM_CRYPTO_ERROR_INVALID_DATA, _("Couldn't decode certificate"));
    X509_free(x);
    ERR_clear_error();
    return TRUE;
}

gboolean
_nm_crypto_verify_pkcs12(const guint8 *data, gsize data_len, const char *password, GError **error)
{
    const unsigned char *p = data;
    PKCS12              *p12;
    int                  good;

    g_return_val_if_fail(data != NULL, FALSE);

    p12 = data_len <= G_MAXINT ? d2i_PKCS12(NULL, &p, (long) data_len) : NULL;
    if (!p12)
        return _no(error, _NM_CRYPTO_ERROR_INVALID_DATA, _("Couldn't decode PKCS#12 file"));
    good = PKCS12_verify_mac(p12, password, -1) == 1
           || ((!password || !password[0]) && PKCS12_verify_mac(p12, password ? NULL : "", 0) == 1);
    PKCS12_free(p12);
    if (!good)
        return _no(error, _NM_CRYPTO_ERROR_DECRYPTION_FAILED, _("Couldn't verify PKCS#12 file"));
    ERR_clear_error();
    return TRUE;
}

gboolean
_nm_crypto_verify_pkcs8(const guint8 *data,
                        gsize         data_len,
                        gboolean      is_encrypted,
                        const char   *password,
                        GError      **error)
{
    EVP_PKEY *k = NULL;
    BIO      *b;

    g_return_val_if_fail(data != NULL, FALSE);

    b = data_len <= G_MAXINT ? BIO_new_mem_buf(data, (int) data_len) : NULL;
    if (b) {
        if (is_encrypted)
            k = d2i_PKCS8PrivateKey_bio(b, NULL, NULL, (void *) (password ?: ""));
        else
            k = d2i_PrivateKey_bio(b, NULL);
    }
    BIO_free(b);
    if (!k)
        return _no(error, _NM_CRYPTO_ERROR_INVALID_DATA, _("Couldn't decode PKCS#8 file"));
    EVP_PKEY_free(k);
    ERR_clear_error();
    return TRUE;
}

gboolean
_nm_crypto_randomize(void *buffer, gsize buffer_len, GError **error)
{
    if (buffer_len > G_MAXINT || RAND_bytes(buffer, (int) buffer_len) != 1)
        return _no(error, _NM_CRYPTO_ERROR_FAILED, _("Failed to generate random data"));
    return TRUE;
}
