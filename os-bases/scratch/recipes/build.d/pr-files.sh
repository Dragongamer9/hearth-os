# Things of one file each (58-programs.list), by name.
case "$name" in
  wsdd) # finds Windows PCs on the home network, and shows this one to them while it shares (Python)
    install -Dm755 src/wsdd.py "$sys/usr/bin/wsdd"; install -Dm644 LICENSE* -t "$sys/usr/share/licenses/wsdd/" 2>/dev/null || install -Dm644 LICEN?E* -t "$sys/usr/share/licenses/wsdd/" ;;
  gocryptfs) # with what it needs in its own archive (vendor/), nothing fetched
    CGO_ENABLED=0 GOFLAGS=-mod=vendor GOTOOLCHAIN=local GOAMD64=v1 go build -trimpath -tags without_openssl -ldflags "-s -w -X main.GitVersion=v$version -X main.GitVersionFuse=vendored" -o gocryptfs-built . > go.log 2>&1 || { echo "error: $name didn't build:"; tail -30 go.log; exit 1; }
    install -Dm755 gocryptfs-built "$sys/usr/bin/gocryptfs"; install -Dm644 LICENSE "$sys/usr/share/licenses/gocryptfs/LICENSE"; "$sys/usr/bin/gocryptfs" -version ;;
  *) echo "error: pr-files doesn't know $name"; exit 1 ;;
esac
