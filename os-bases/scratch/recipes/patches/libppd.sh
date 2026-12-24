# There's no Ghostscript, pdftops or the like here (no PostScript printers): its code still wants one named.
sed -i 's/^CUPS_PDFTOPS_RENDERER=""$/CUPS_PDFTOPS_RENDERER=PDFTOPS/' configure
grep -q '^CUPS_PDFTOPS_RENDERER=PDFTOPS$' configure || { echo "error: libppd's configure changed: look at recipes/patches/libppd.sh"; exit 1; }
