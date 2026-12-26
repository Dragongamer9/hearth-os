# Hearth's own services inside the started system: what starts by itself runs, a switch turns its service on and off, and what you set is
# back after a start (parity/test/services_check.py).
export PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C.UTF-8 PYTHONDONTWRITEBYTECODE=1
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac
exec timeout -k 5 400 python3 /usr/share/hearth/checks/services_check.py
