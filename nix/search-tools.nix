# Search and jumps (153 phase 2): fd (`s`, `z`'s list), ripgrep (`S`) and
# zoxide (`Z`, `zoxide add`). On the package's PATH; the dev shell and the
# test check have them for the search tests.
pkgs:
with pkgs; [
    fd
    ripgrep
    zoxide
]
