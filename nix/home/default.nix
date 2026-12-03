# programs.spectra.files: the files app, with or without the shell.
import ((import ../sources.nix).kit + "/nix/modules/lib/app.nix") {
    name = "files";
    file = "files.toml";
    package = ../package.nix;
    options = ../options/generated/files.nix;
    example = ''{ mgr.show_hidden = true; }'';
    what = ''
        the files app: spectra-files (the service, the window and the
        FileChooser portal backend; the portal also needs the NixOS module's
        programs.spectra.files.portal)'';
    unit = cfg: {
        description = "Spectra files service";
        exec = "${cfg.package}/bin/spectra-files serve";
    };
}
