#!/usr/bin/env bash
# The live check of root connections (155 round 3): `sftp+sudo://` over a
# throwaway sshd and `sudo:///` here, inside tools/sandbox. Never a real
# host, never the real sudo.
#   nix develop -c tools/files-live/root.sh <outdir> [spectra-files binary]
# Inside the sandbox as remote.sh: our own network and mount namespace
# (root of it, so sshfs mounts FUSE without setuid helpers), an OpenSSH
# sshd as our own user on 10.99.0.1 with a temp host key, a temp user key
# in its own ssh-agent, a passwd copy (home on a temp dir, /bin/sh) and no
# nscd, so nothing of the real home is read. sudo cannot work in a user
# namespace (setuid), so the server has a FAKE `sudo` first on its PATH:
# NOPASSWD or a password (a ticket per parent process, as sudo's default
# without a tty), and it runs the command in a new user namespace where
# it has root's rights over our files (CAP_DAC_OVERRIDE): a folder with
# mode 000 stands for "root only". The real window on a private Xvfb, keys
# by xdotool, for the password ask and the screenshots.
# 1. NOPASSWD, sftp-server found by `command -v`: connect, read and write
#    in the 000 folder (a plain sftp session as the user cannot list it);
#    U disconnects (unmounted).
# 2. A password: the ask (sudo's, "Forget" preselected), a wrong one ("Sorry,
#    try again."), the right one; the root chip and the ROOT pill.
# 3. A NAS-like server: sftp-server off PATH at its own path: not found
#    (the error), then found through [places] servers' sftp_server.
# 4. This computer: `sudo:///` with the fake sudo and the package's
#    sftp-server (SPECTRA_FILES_SFTP_SERVER).
# Owners: the server's passwd and group are its own (sshd's mount
# namespace) and name 65534 srvweb:srvmedia; a file of that id shows those
# names over `sftp+sudo://` (sshfs keeps the server's ids, the names come
# from the server), and this computer's (nobody nogroup) over `sudo:///`.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
    store() { nix build --no-link --print-out-paths --inputs-from "$repo" "nixpkgs#$1" | grep -v -- '-man$' | tail -n 1; }
    py=$(nix build --no-link --print-out-paths --impure --expr \
        "(builtins.getFlake \"git+file://$repo\").inputs.nixpkgs.legacyPackages.\${builtins.currentSystem}.python3.withPackages (p: [ p.pygobject3 ])")
    SANDBOX_OPTS=(--env "OPENSSH=$(store openssh)" --env "SSHFS=$(store sshfs-fuse)" --env "FUSE3=$(store fuse3)" --env "PY=$py")
fi
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: root.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
stage=${3:-outer}
mkdir -p "$out"
shell=$(cd "$here/../../shell" && pwd)
T=$XDG_RUNTIME_DIR/t
port=2222

if [ "$stage" = outer ]; then
    cp "$bin" "$out/spectra-files"
    mkdir -p "$T/srv/vault" "$T/bin" "$T/home/.ssh" "$T/nas/libexec" "$T/local/vault"
    printf 'only root reads this\n' >"$T/srv/vault/secret.txt"
    printf 'local root\n' >"$T/local/vault/here.txt"
    chmod 000 "$T/srv/vault"
    export PATH=$OPENSSH/bin:$PATH
    ssh-keygen -q -t ed25519 -N '' -f "$T/hostkey"
    ssh-keygen -q -t ed25519 -N '' -f "$T/userkey"
    cp "$T/userkey.pub" "$T/authorized_keys"
    cp "$OPENSSH/libexec/sftp-server" "$T/bin/sftp-server"
    cp "$OPENSSH/libexec/sftp-server" "$T/nas/libexec/sftp-server"
    printf 'nopasswd\n' >"$T/sudo-mode"
    printf 'hunter2\n' >"$T/sudo-pass"
    cat >"$T/bin/sudo" <<S
#!/bin/sh
# FAKE sudo for root.sh only (the real one cannot run in a user namespace).
mode=\$(cat "$T/sudo-mode"); pass=\$(cat "$T/sudo-pass"); ticket="$T/ticket-\$PPID"
case "\$1" in
-S) IFS= read -r given
    if [ "\$mode" = nopasswd ] || [ "\$given" = "\$pass" ]; then : >"\$ticket"; exit 0; fi
    echo "sudo: 1 incorrect password attempt" >&2; exit 1 ;;
-n) shift
    if [ "\$mode" = nopasswd ] || [ -e "\$ticket" ]; then exec unshare --map-root-user -- "\$@"; fi
    echo "sudo: a password is required" >&2; exit 1 ;;
esac
echo "fake sudo: \$*: not handled" >&2; exit 1
S
    chmod +x "$T/bin/sudo"
    tools=$(dirname "$(command -v unshare)"):$(dirname "$(command -v cat)")
    printf 'PATH=%s\n' "$T/bin:$tools" >"$T/home/.ssh/environment"
    cat >"$T/sshd_config" <<C
Port $port
ListenAddress 10.99.0.1
HostKey $T/hostkey
PidFile $T/sshd.pid
AuthorizedKeysFile $T/authorized_keys
StrictModes no
UsePAM no
PasswordAuthentication no
PermitUserEnvironment PATH
Subsystem sftp internal-sftp
C
    rc=0
    unshare --user --map-root-user --mount --net -- env STAGE_USER="$(id -un)" STAGE_UID="$(id -u)" \
        STAGE_GID="$(id -g)" bash "$0" "$out" "$bin" inner || rc=$?
    exit "$rc"
fi

if [ "$stage" = inner ]; then
    export PATH=$OPENSSH/bin:$PATH
    ip link set lo up
    ip addr add 10.99.0.1/32 dev lo
    # sshd reads the user from passwd (nscd would answer with the real one).
    # The server's passwd and group, in sshd's own mount namespace: our
    # home on a temp dir, /bin/sh, and 65534 named as only the server does.
    sed "s#^$STAGE_USER:\([^:]*\):\([^:]*\):\([^:]*\):\([^:]*\):[^:]*:.*#$STAGE_USER:\1:\2:\3:\4:$T/home:/bin/sh#" /etc/passwd |
        awk -F: -v OFS=: '$3 == 65534 { $1 = "srvweb" } 1' >"$T/passwd"
    awk -F: -v OFS=: '$3 == 65534 { $1 = "srvmedia" } 1' /etc/group >"$T/group"
    if [ -d /run/nscd ]; then mount -t tmpfs none /run/nscd; fi
    # A file of an id we don't map (a store file: root's, 65534 here).
    for d in "$T/srv" "$T/local"; do
        : >"$d/system.conf"
        mount --bind "$(readlink -f "$OPENSSH/bin/ssh")" "$d/system.conf"
    done
    unshare --mount -- sh -c 'mount --bind "$1" /etc/passwd && mount --bind "$2" /etc/group && shift 2 && exec "$@"' \
        sh "$T/passwd" "$T/group" \
        unshare --user --map-user="$STAGE_UID" --map-group="$STAGE_GID" -- \
        "$OPENSSH/bin/sshd" -D -e -f "$T/sshd_config" 2>"$out/sshd.log" &
    eval "$(ssh-agent -s)" >/dev/null
    ssh-add -q "$T/userkey"
    sleep 1
    mount --bind "$HOME" /root
    mkdir -p "$HOME/.ssh"
    printf '[10.99.0.1]:%s %s\n' "$port" "$(cut -d' ' -f1,2 "$T/hostkey.pub")" >"$HOME/.ssh/known_hosts"
    : >"$T/empty_ssh_config"
    mount --bind "$T/empty_ssh_config" /etc/ssh/ssh_config
    cat >"$T/bus.conf" <<B
<busconfig><type>session</type><listen>unix:dir=$T</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
B
    exec dbus-run-session --config-file="$T/bus.conf" -- bash "$0" "$out" "$bin" run
fi

# stage run: on the private bus, as root of the nested namespace.
export PATH=$out:$T/bin:$OPENSSH/bin:$SSHFS/bin:$FUSE3/bin:$PATH
export SPECTRA_FILES=$out/spectra-files SPECTRA_FILES_SHELL_DIR=$shell
export SPECTRA_FILES_SFTP_SERVER=$OPENSSH/libexec/sftp-server
export SPECTRA_FILES_CONFIG=$HOME/files.toml
: >"$SPECTRA_FILES_CONFIG"
pids=()
cleanup() {
    spectra-files quit 2>/dev/null || true
    sleep 0.5
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
}
trap cleanup EXIT
"$PY/bin/python3" -I -W ignore "$here/fake-notifyd.py" >"$out/notifications.log" 2>&1 &
pids+=($!)
mkdir -p "$HOME/work"
printf 'written as root\n' >"$HOME/work/note.txt"
spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited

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
settle() {
    for _ in $(seq 100); do
        spectra-files tasks | grep -qE ' (waiting|[0-9]+%) ' || return 0
        sleep 0.2
    done
}
cwd() { spectra-files run noop | sed 's/ \[.*//'; }
# Waits until the tab is in a root connection's folder.
in_root() {
    for _ in $(seq 100); do
        case $(cwd) in */spectra-files/root/*) return 0 ;; esac
        sleep 0.1
    done
    return 1
}
mounted() { grep -q " $XDG_RUNTIME_DIR/spectra-files/root/$1 " /proc/self/mounts; }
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
U=$STAGE_USER
loc="sftp+sudo://$U@10.99.0.1:$port$T/srv"
name="sftp+sudo:host=10.99.0.1,port=$port,user=$U"

echo "== 1. NOPASSWD, sftp-server by command -v"
if ssh -o BatchMode=yes -p "$port" "$U@10.99.0.1" "ls $T/srv/vault" >/dev/null 2>&1; then
    bad "a plain session lists the 000 folder (the check proves nothing)"
else
    ok "a plain ssh session as $U cannot list the 000 folder"
fi
spectra-files run "connect $loc" >/dev/null
if in_root; then ok "connected as root: $(cwd)"; else bad "not connected: $(cwd)"; fi
r=$(cwd)
expect_owner "$r" system.conf "srvweb srvmedia" "the server's names"
expect_owner "$r" vault "root root" "root's folder"
spectra-files run "cd '$r/vault/secret.txt'" yank 'cd ~/work' paste >/dev/null
settle
[ "$(cat "$HOME/work/secret.txt" 2>/dev/null)" = "only root reads this" ] && ok "read the root-only file" || bad "could not read the root-only file"
spectra-files run "cd ~/work/note.txt" yank "cd '$r/vault'" paste >/dev/null
settle
spectra-files run "cd '$r/vault'" >/dev/null
sleep 0.5
shot root-folder
[ -e "$T/srv/vault/note.txt" ] && ok "wrote into the root-only folder" || bad "could not write there"
spectra-files run unmount >/dev/null
sleep 2
if mounted "$name"; then bad "still mounted after U"; else ok "U: disconnected and unmounted ($(cwd))"; fi

echo "== 2. sudo wants a password"
printf 'password\n' >"$T/sudo-mode"
spectra-files run 'cd ~' >/dev/null
keys g n
typed "$loc"
keys Return
sleep 3
shot sudo-ask
typed wrong-one
keys Return
sleep 3
shot sudo-again
grep -q "Sorry, try again" "$out/window.log" 2>/dev/null || true
typed hunter2
keys Return
if in_root; then ok "the right password after a wrong one: $(cwd)"; else bad "not connected after the password: $(cwd)"; fi
sleep 1
shot root-chip
spectra-files run unmount >/dev/null
sleep 2

echo "== 3. a NAS: sftp-server at its own path"
rm "$T/bin/sftp-server"
spectra-files run 'cd ~' "connect $loc" >/dev/null
sleep 4
case $(cwd) in */spectra-files/root/*) bad "connected without an sftp-server?" ;; *) ok "not found: refused ($(cwd))" ;; esac
keys Escape
printf '[places]\nservers = [{ uri = "sftp+sudo://%s@10.99.0.1:%s/", name = "nas", sftp_server = "%s" }]\n' \
    "$U" "$port" "$T/nas/libexec/sftp-server" >"$SPECTRA_FILES_CONFIG"
for _ in $(seq 30); do
    grep -q "config reloaded" "$out/service.log" && break
    sleep 0.1
done
printf 'nopasswd\n' >"$T/sudo-mode"
spectra-files run "connect $loc" >/dev/null
if in_root; then ok "found through [places] servers' sftp_server"; else bad "not connected with sftp_server: $(cwd)"; fi
spectra-files run places >/dev/null
sleep 1
shot places-root
spectra-files run "cd '$(cwd)'" >/dev/null 2>&1 || true

echo "== 4. this computer as root"
spectra-files run "connect sudo://$T/local" >/dev/null
if in_root; then ok "sudo:/// connected: $(cwd)"; else bad "sudo:/// not connected: $(cwd)"; fi
l=$(cwd)
[ -e "$l/vault/here.txt" ] && ok "lists through the local root connection" || bad "no listing through it"
expect_owner "$l" system.conf "nobody nogroup" "this computer's names"
spectra-files run sudo >/dev/null
sleep 1
case $(cwd) in "$T/local") ok "g r again: back to the plain folder" ;; *) bad "g r again: $(cwd)" ;; esac

echo "== the window's errors"
grep -E "TypeError|ReferenceError|ERROR" "$out/window.log" | grep -vE "HYPRLAND|Hyprland|GlobalShortcut|global_shortcuts" || true
echo "notifications (fake server):"
sed 's/^/  /' "$out/notifications.log"
echo "service log:"
sed 's/^/  /' "$out/service.log" | tail -n 12
[ "$fails" = 0 ] && echo "ROOT OK" || {
    echo "ROOT FAILED: $fails"
    exit 1
}
