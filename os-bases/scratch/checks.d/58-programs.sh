# The programs controls start (programs/README.md), inside the started system: each is there and does its work, the way Hearth's own
# helpers ask it (programs/test/programs_check.py).
export PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C.UTF-8 PYTHONDONTWRITEBYTECODE=1
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac
exec timeout -k 5 700 python3 /usr/share/hearth/checks/programs_check.py
