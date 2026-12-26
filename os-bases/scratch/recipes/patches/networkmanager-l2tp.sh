# NSS is used for certificates with Libreswan, another IPsec program than ours (strongSwan): it isn't here, and asking for it says so.
cat > shared/nm-l2tp-crypto-nss.c <<'C'
/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* Hearth: no NSS here, so no certificates in Libreswan's store. */
#include "nm-default.h"
#include "nm-l2tp-crypto-nss.h"
static gboolean no(GError **error)
{
    g_set_error_literal(error, NM_VPN_PLUGIN_ERROR, NM_VPN_PLUGIN_ERROR_LAUNCH_FAILED, "Libreswan's certificates aren't supported on this system");
    return FALSE;
}
gboolean crypto_init_nss(const char *db_dir, GError **error) { (void) db_dir; return no(error); }
gboolean crypto_deinit_nss(GError **error) { (void) error; return TRUE; }
gboolean crypto_import_nss_pkcs12(const GByteArray *p12_data, GError **error) { (void) p12_data; return no(error); }
C
sed -i "s/FOO=`\$PKG_CONFIG --cflags --libs nss`/FOO=`true`/" configure
if grep -q 'libs nss`' configure; then echo "error: networkmanager-l2tp's configure changed: it still wants NSS"; exit 1; fi
