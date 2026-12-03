# programs.spectra.files.portal: spectra-files as xdg-desktop-portal's FileChooser backend.
{
    config,
    lib,
    pkgs,
    ...
}: let
    cfg = config.programs.spectra.files.portal;
    # Only the backend's description; the binary comes from the user's
    # package (home-manager's programs.spectra.files), D-Bus activated.
    portal = pkgs.runCommandLocal "spectra-files-portal" {} ''
        install -Dm644 ${../spectra-files.portal} $out/share/xdg-desktop-portal/portals/spectra-files.portal
    '';
    chooser = "org.freedesktop.impl.portal.FileChooser";
in {
    options.programs.spectra.files.portal = {
        enable = lib.mkEnableOption ''
            spectra-files as the FileChooser backend of xdg-desktop-portal: every
            app's Open and Save dialog (Firefox, GTK and Qt apps, Flatpaks) becomes
            a Files picker window. Needs `programs.spectra.files.enable` in
            home-manager (the binary and its D-Bus activation file). Takes effect
            when xdg-desktop-portal restarts (the next login)'';
        desktops = lib.mkOption {
            type = lib.types.listOf lib.types.str;
            default = ["hyprland"];
            description = ''
                The `xdg.portal.config` desktops (XDG_CURRENT_DESKTOP) that get
                `spectra-files` first for FileChooser.'';
        };
        next = lib.mkOption {
            type = lib.types.listOf lib.types.str;
            default = ["gtk"];
            description = ''
                The FileChooser backends after `spectra-files`, used when it is
                not installed for the user.'';
        };
    };

    config = lib.mkIf cfg.enable {
        xdg.portal.extraPortals = [portal];
        xdg.portal.config = lib.genAttrs cfg.desktops (_: {
            ${chooser} = ["spectra-files"] ++ cfg.next;
        });
    };
}
