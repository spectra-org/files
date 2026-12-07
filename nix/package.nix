# spectra-files: the files service, its CLI, the window, the picker window and the FileChooser portal.
{
    lib,
    stdenvNoCC,
    makeWrapper,
    makeDesktopItem,
    copyDesktopItems,
    quickshell,
    qt6,
    xdg-utils,
    xdg-terminal-exec,
    _7zz,
    fd,
    ripgrep,
    zoxide,
    pipewire,
    openssh,
    sshfs-fuse,
    ffmpeg-headless,
    poppler-utils,
    imagemagick,
    resvg,
    callPackage,
    spectra-workspace ? callPackage ./workspace.nix {},
    spectra-qml-kit ? callPackage ((import ./sources.nix).kit + "/qml/nix/package.nix") {},
    # The preview tools (ffmpeg, poppler, resvg, ImageMagick; ~250 MB): video
    # frames and lengths, PDF pages, SVG, HEIC/AVIF/JXL/TIFF. Without them
    # those files get the card (type, size, mime, "needs ffmpeg"); 7zz (archive
    # listings and Extract here) and pw-dump for screen shares stay.
    #   programs.spectra.files.package = pkgs.spectra-files.override {previewTools = false;};
    previewTools ? true,
}:
stdenvNoCC.mkDerivation {
    pname = "spectra-files";
    version = (lib.importTOML ../crates/files-service/Cargo.toml).package.version;

    src = lib.fileset.toSource {
        root = ./..;
        fileset = lib.fileset.unions [
            # Without the modules: no build reads them.
            (lib.fileset.difference ./.. (lib.fileset.unions [./home ./nixos]))
        ];
    };

    nativeBuildInputs = [makeWrapper copyDesktopItems];
    dontWrapQtApps = true;

    desktopItems = [
        (makeDesktopItem {
            name = "spectra-files";
            desktopName = "Spectra Files";
            genericName = "File Manager";
            comment = "Browse and manage files, with yazi's keys";
            exec = "spectra-files app";
            icon = "spectra-files";
            categories = ["System" "FileTools" "FileManager"];
            startupWMClass = "spectra-files"; # the app's app id
        })
    ];

    dontConfigure = true;
    dontBuild = true;
    installPhase = ''
        runHook preInstall
        install -Dm755 ${spectra-workspace}/bin/spectra-files $out/bin/spectra-files
        mkdir -p $out/share/spectra-files
        # The app and the kit it links to (core, blocks, motion, Look, fonts) as files.
        ${spectra-qml-kit.linkIn} shell
        cp -rL shell $out/share/spectra-files/shell
        chmod -R u+w $out/share/spectra-files/shell
        install -Dm644 nix/spectra-files.svg $out/share/icons/hicolor/scalable/apps/spectra-files.svg
        # The portal backend, started by D-Bus when xdg-desktop-portal asks
        # (only once portals.conf names it: the NixOS module).
        install -Dm644 nix/spectra-files.portal $out/share/xdg-desktop-portal/portals/spectra-files.portal
        mkdir -p $out/share/dbus-1/services
        cat >$out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.spectra.files.service <<SERVICE
        [D-BUS Service]
        Name=org.freedesktop.impl.portal.desktop.spectra.files
        Exec=$out/bin/spectra-files portal
        SERVICE
        wrapProgram $out/bin/spectra-files \
          --set-default SPECTRA_QS ${quickshell}/bin/qs \
          --prefix QT_PLUGIN_PATH : ${qt6.qtimageformats}/${qt6.qtbase.qtPluginPrefix} \
          --set-default SPECTRA_FILES $out/bin/spectra-files \
          --set-default SPECTRA_FILES_SHELL_DIR $out/share/spectra-files/shell \
          --set-default SPECTRA_FILES_SFTP_SERVER ${openssh}/libexec/sftp-server \
          --prefix PATH : ${lib.makeBinPath ([xdg-utils xdg-terminal-exec _7zz pipewire fd ripgrep zoxide] ++ lib.optionals previewTools [ffmpeg-headless poppler-utils imagemagick resvg])} \
          --suffix PATH : ${lib.makeBinPath [sshfs-fuse openssh]}
        runHook postInstall
    '';

    passthru = {inherit spectra-workspace;};

    meta = {
        description = "Spectra Files: a file manager that works like yazi, in Spectra's look, and a FileChooser portal";
        license = lib.licenses.gpl3Only;
        mainProgram = "spectra-files";
    };
}
