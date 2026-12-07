#!/usr/bin/env bash
# The live check of servers (155): GVfs through GIO against throwaway
# servers on 127.0.0.1, copying both ways, inside tools/sandbox. Never a
# real host, never the user's gvfsd, udisks, keyring or session bus.
#   nix develop -c tools/files-live/remote.sh <outdir> [spectra-files binary]
# Inside the sandbox: an OpenSSH sshd (a temp host key, a temp user key in
# its own ssh-agent, public keys only) and a WebDAV server (rclone, a temp
# user and password) on random ports; then a nested user namespace where we
# are root of our own mount namespace, so gvfsd-fuse can mount GVfs' FUSE
# folder (no setuid fusermount): an empty /etc/ssh/ssh_config over the
# system's, our HOME over /root (ssh reads ~ from passwd), a private bus
# with no service files, our own gvfsd (it starts gvfsd-fuse), the service
# and the real window on a private Xvfb, keys by xdotool.
# The server has its own passwd and group (sshd in a mount namespace of
# its own): we log in as `srvuser`, a name only the server has, and its
# folder holds a file of ours (srvuser:srvstaff there) and one of an id
# this namespace does not map (65534: srvweb:srvmedia there, nobody here).
# 1. sftp: g n, the URI, Enter; the new host key's confirm (y); the
#    owners are the server's names; copy local→remote and remote→local;
#    create and permanently delete there.
# 2. WebDAV: g n, the URI; the user and the password asked with Nautilus'
#    choices (until logout); no owner shown; copy both ways; U
#    disconnects; connecting again is answered from memory (no ask).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
    store() { nix build --no-link --print-out-paths --inputs-from "$repo" "nixpkgs#$1" | grep -v -- '-man$' | tail -n 1; }
    SANDBOX_OPTS=(--env "GVFS=$(store gvfs)" --env "OPENSSH=$(store openssh)" --env "RCLONE=$(store rclone)")
fi
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: remote.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
stage=${3:-outer}
mkdir -p "$out"
shell=$(cd "$here/../../shell" && pwd)
T=$XDG_RUNTIME_DIR/t

if [ "$stage" = outer ]; then
    cp "$bin" "$out/spectra-files"
    mkdir -p "$T/srv" "$T/dav"
    printf 'from the server\n' >"$T/srv/remote.txt"
    printf 'from the dav server\n' >"$T/dav/dav.txt"
    export PATH=$OPENSSH/bin:$RCLONE/bin:$PATH
    ssh-keygen -q -t ed25519 -N '' -f "$T/hostkey"
    ssh-keygen -q -t ed25519 -N '' -f "$T/userkey"
    cp "$T/userkey.pub" "$T/authorized_keys"
    sport=$((20000 + RANDOM % 10000))
    dport=$((30000 + RANDOM % 10000))
    cat >"$T/sshd_config" <<C
Port $sport
ListenAddress 10.99.0.1
HostKey $T/hostkey
PidFile $T/sshd.pid
AuthorizedKeysFile $T/authorized_keys
StrictModes no
UsePAM no
PasswordAuthentication no
Subsystem sftp internal-sftp
C
    rc=0
    # Our own network namespace too: a non-loopback address for sshd, so
    # ssh checks the host key (GVfs skips it for 127.x).
    unshare --user --map-root-user --mount --net -- env STAGE_USER="$(id -un)" STAGE_UID="$(id -u)" \
        STAGE_GID="$(id -g)" SPORT=$sport DPORT=$dport bash "$0" "$out" "$bin" inner || rc=$?
    exit "$rc"
fi

if [ "$stage" = inner ]; then
    export PATH=$OPENSSH/bin:$RCLONE/bin:$PATH
    ip link set lo up
    ip addr add 10.99.0.1/32 dev lo
    # The server's own users and groups: ours renamed, 65534 renamed.
    awk -F: -v OFS=: -v u="$STAGE_USER" '$1 == u { $1 = "srvuser" } $3 == 65534 { $1 = "srvweb" } 1' \
        /etc/passwd >"$T/srv-passwd"
    awk -F: -v OFS=: -v g="$STAGE_GID" '$3 == g { $1 = "srvstaff" } $3 == 65534 { $1 = "srvmedia" } 1' \
        /etc/group >"$T/srv-group"
    # A file of an id we don't map (a store file: root's, 65534 here).
    : >"$T/srv/system.conf"
    mount --bind "$(readlink -f "$OPENSSH/bin/ssh")" "$T/srv/system.conf"
    # sshd as our own user again (root here has no sshd user to drop to),
    # in a mount namespace with the server's passwd and group (and no nscd:
    # it would answer with the real ones).
    unshare --mount -- sh -c 'mount --bind "$1" /etc/passwd && mount --bind "$2" /etc/group &&
        { [ ! -d /run/nscd ] || mount -t tmpfs none /run/nscd; } && shift 2 && exec "$@"' \
        sh "$T/srv-passwd" "$T/srv-group" \
        unshare --user --map-user="$STAGE_UID" --map-group="$STAGE_GID" -- \
        "$OPENSSH/bin/sshd" -D -e -f "$T/sshd_config" 2>"$out/sshd.log" &
    rclone serve webdav "$T/dav" --addr "127.0.0.1:$DPORT" --user davuser --pass davsecret \
        --config /dev/null >"$out/webdav.log" 2>&1 &
    eval "$(ssh-agent -s)" >/dev/null
    ssh-add -q "$T/userkey"
    sleep 1
    # Root of our own mount namespace: FUSE mounts without setuid helpers.
    mount --bind "$HOME" /root
    : >"$T/empty_ssh_config"
    mount --bind "$T/empty_ssh_config" /etc/ssh/ssh_config
    cat >"$T/bus.conf" <<B
<busconfig><type>session</type><listen>unix:dir=$T</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
B
    exec dbus-run-session --config-file="$T/bus.conf" -- bash "$0" "$out" "$bin" run
fi

# stage run: on the private bus, as root of the nested namespace.
export PATH=$out:$OPENSSH/bin:$PATH
export GIO_EXTRA_MODULES=$GVFS/lib/gio/modules SPECTRA_FILES=$out/spectra-files SPECTRA_FILES_SHELL_DIR=$shell
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT
GVFS_DEBUG=1 "$GVFS/libexec/gvfsd" >"$out/gvfsd.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    [ -d "$XDG_RUNTIME_DIR/gvfs" ] && break
    sleep 0.1
done
w=$HOME/work
mkdir -p "$w"
printf 'from here\n' >"$w/local.txt"
printf 'to the dav server\n' >"$w/up.txt"

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited
spectra-files run 'cd ~/work' >/dev/null

. "$here/../lib/xvfb.sh"
xvfb_up 1400x900x24 "$out/xvfb.log"
pids+=("$XVFB_PID")
export DISPLAY=$XVFB_DISPLAY QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
qs -p "$shell/files-app.qml" >"$out/window.log" 2>&1 &
pids+=($!)
win=""
for _ in $(seq 100); do
    win=$(xdotool search --name '^Spectra Files$' 2>/dev/null | head -n 1 || true)
    [ -n "$win" ] && break
    sleep 0.1
done
[ -n "$win" ] || {
    echo "no window" >&2
    cat "$out/window.log" >&2
    exit 1
}
xdotool windowfocus --sync "$win"
sleep 1
keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.15
    done
    sleep 0.8
}
typed() {
    xdotool type --delay 30 "$1"
    sleep 0.3
}
shot() { import -window root "$out/$1.png" 2>/dev/null || true; }
# Waits until the task list has nothing running.
settle() {
    for _ in $(seq 100); do
        spectra-files tasks | grep -qE ' (waiting|[0-9]+%) ' || return 0
        sleep 0.2
    done
}
cwd() { spectra-files run noop | sed 's/ \[.*//'; }
# What Files shows as the owner and group of <name> in <dir>.
owner_of() { spectra-files run --rows "cd '$1'" | awk -F'\t' -v n="  $2" '$1 == n { print $3 " " $4 }'; }
# Waits for <dir> <name> to show <want> (names come from the server).
expect_owner() {
    local got=""
    for _ in $(seq 50); do
        got=$(owner_of "$1" "$2")
        [ "$got" = "$3" ] && break
        sleep 0.2
    done
    [ "$got" = "$3" ] && ok "$4: $2 shows '$got'" || bad "$4: $2 shows '$got', not '$3'"
}
ok() { echo "OK   $*"; }
bad() {
    echo "FAIL $*"
    fails=$((fails + 1))
}
fails=0

echo "== 1. sftp://srvuser@10.99.0.1:$SPORT$T/srv"
keys g n
typed "sftp://srvuser@10.99.0.1:$SPORT$T/srv"
keys Return
sleep 3
shot sftp-hostkey
keys y
for _ in $(seq 50); do
    case $(cwd) in */gvfs/sftp:*) break ;; esac
    sleep 0.2
done
sftp=$(cwd)
case $sftp in */gvfs/sftp:*"$T/srv") ok "connected, in $sftp" ;; *) bad "not in the server's folder: $sftp" ;; esac
shot sftp-folder
expect_owner "$sftp" remote.txt "srvuser srvstaff" "sftp, the server's names"
expect_owner "$sftp" system.conf "srvweb srvmedia" "sftp, an id only the server names"
spectra-files run "cd ~/work/local.txt" yank "cd '$sftp'" paste >/dev/null
settle
[ "$(cat "$T/srv/local.txt" 2>/dev/null)" = "from here" ] && ok "copied local → sftp" || bad "local → sftp"
spectra-files run "cd '$sftp/remote.txt'" yank 'cd ~/work' paste >/dev/null
settle
[ "$(cat "$w/remote.txt" 2>/dev/null)" = "from the server" ] && ok "copied sftp → local" || bad "sftp → local"
spectra-files run "cd '$sftp'" >/dev/null
keys a
typed "made-there.txt"
keys Return
[ -e "$T/srv/made-there.txt" ] && ok "created on the server" || bad "create on the server"
spectra-files run "cd '$sftp/made-there.txt'" >/dev/null
keys d
shot sftp-delete
keys y
settle
[ ! -e "$T/srv/made-there.txt" ] && ok "d on the server: permanently deleted after its confirm" || bad "delete on the server"
spectra-files tasks | tail -n 4

echo "== 2. dav://davuser@127.0.0.1:$DPORT/"
spectra-files run 'cd ~/work' >/dev/null
keys g n
typed "dav://davuser@127.0.0.1:$DPORT/"
keys Return
sleep 3
shot dav-ask-1
# The user is in the location: GVfs asks the password only.
typed davsecret
shot dav-password
keys Return
for _ in $(seq 50); do
    case $(cwd) in */gvfs/dav:*) break ;; esac
    sleep 0.2
done
dav=$(cwd)
case $dav in */gvfs/dav:*) ok "connected, in $dav" ;; *) bad "not in the dav folder: $dav" ;; esac
shot dav-folder
expect_owner "$dav" dav.txt " " "dav has no owner"
spectra-files run "cd ~/work/up.txt" yank "cd '$dav'" paste >/dev/null
settle
# gvfsd-fuse uploads on close: the file may land a moment after the task.
for _ in $(seq 30); do
    [ -s "$T/dav/up.txt" ] && break
    sleep 0.1
done
[ "$(cat "$T/dav/up.txt" 2>/dev/null)" = "to the dav server" ] && ok "copied local → dav" || bad "local → dav"
spectra-files run "cd '$dav/dav.txt'" yank 'cd ~/work' paste >/dev/null
settle
[ "$(cat "$w/dav.txt" 2>/dev/null)" = "from the dav server" ] && ok "copied dav → local" || bad "dav → local"
spectra-files run "cd '$dav'" >/dev/null
keys U
sleep 2
case $(cwd) in places:) ok "U disconnected; the tab is in Places" ;; *) bad "after U: $(cwd)" ;; esac
spectra-files run "connect dav://davuser@127.0.0.1:$DPORT/" >/dev/null
for _ in $(seq 50); do
    case $(cwd) in */gvfs/dav:*) break ;; esac
    sleep 0.2
done
case $(cwd) in */gvfs/dav:*) ok "connected again without asking (until logout)" ;; *) bad "again: $(cwd)" ;; esac
shot places-after
spectra-files run places >/dev/null
sleep 1
shot places
echo "== the window's errors"
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true
echo "service log:"
sed 's/^/  /' "$out/service.log" | tail -n 20
[ "$fails" = 0 ] && echo "REMOTE OK" || {
    echo "REMOTE FAILED: $fails"
    exit 1
}
