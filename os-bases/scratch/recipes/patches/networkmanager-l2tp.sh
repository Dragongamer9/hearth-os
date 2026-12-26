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
sed -i 's/FOO=`$PKG_CONFIG --cflags --libs nss`/FOO=`true`/' configure
if grep -q 'libs nss`' configure; then echo "error: networkmanager-l2tp's configure changed: it still wants NSS"; exit 1; fi
# The key two sides share is written to a file for strongSwan, and stayed in it afterwards: emptied when the VPN is off.
sed -i 's|^    g_message("ipsec shut down");|    if (truncate(NM_IPSEC_SECRETS_DIR "/ipsec.nm-l2tp.secrets", 0) < 0 \&\& errno != ENOENT)\n        g_message("the key is still in " NM_IPSEC_SECRETS_DIR);\n&|' src/nm-l2tp-service.c
grep -q 'truncate(NM_IPSEC' src/nm-l2tp-service.c || { echo "error: networkmanager-l2tp's source changed: its key would stay in a file"; exit 1; }
# One that couldn't connect left strongSwan running and listening: ended too.
sed -i '/if (!nm_l2tp_start_ipsec(NM_L2TP_PLUGIN(plugin), s_vpn, error))/{n;s|            return FALSE;|        {\n            nm_l2tp_stop_ipsec(priv);\n            return FALSE;\n        }|}' src/nm-l2tp-service.c
grep -q '^            nm_l2tp_stop_ipsec(priv);' src/nm-l2tp-service.c || { echo "error: networkmanager-l2tp's source changed: a failed one would go on listening"; exit 1; }
