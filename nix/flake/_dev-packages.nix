pkgs:
with pkgs;
    [
        socat
        dbus
        glib # gdbus, for the portal check
        xvfb
        coreutils
        xdotool
        xclip # the path bar check's clipboard, on its private Xvfb only
        exiftool # the gallery's sample photo (tools/gallery/previews.sh)
        sshfs-fuse # root connections (sshfs over sudo's sftp-server, 155)
    ]
    ++ import ../preview-tools.nix pkgs
    ++ import ../search-tools.nix pkgs
