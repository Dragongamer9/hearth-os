systemctl daemon-reload || true
# settled at every start, and the boot entry kept current; the card tier only while it's turned on
systemctl enable hearth-memory-boot.service hearth-memory-boot-entry.path >/dev/null 2>&1 || true
systemctl start hearth-memory-boot-entry.path >/dev/null 2>&1 || true
if [ -f /etc/hearth/memory-system.json ] && grep -q '"on": true' /etc/hearth/memory-system.json; then
  systemctl restart hearth-memory-card.service >/dev/null 2>&1 || true
fi
