# Sourced by every live check: `assert_limited [binary]` right after its
# service answers aborts the check unless that service runs limited to the
# sandbox's own folders (SPECTRA_SANDBOX / SPECTRA_FILES_ROOTS). tools/sandbox
# keeps the host's mounts visible; limited, Files neither lists their trashes
# or devices nor writes outside its roots.
assert_limited() {
    local bin=${1:-spectra-files} s
    if [ "${SPECTRA_SANDBOX:-}" != 1 ]; then
        echo "ABORT: not inside tools/sandbox" >&2
        exit 1
    fi
    if ! s=$("$bin" status 2>&1); then
        echo "ABORT: no service answers: $s" >&2
        exit 1
    fi
    case $s in
    *"roots: limited to "*) ;;
    *)
        echo "ABORT: the service is not limited to the sandbox's folders:" >&2
        echo "$s" >&2
        exit 1
        ;;
    esac
}
