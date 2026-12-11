# Files' home-manager module evaluates on its own, without the shell's
# modules or home-manager itself (179: Files on another desktop): stub
# options stand in for home-manager's; nothing is built but the TOML.
{self, ...}: {
    perSystem = {
        lib,
        pkgs,
        ...
    }: let
        any = lib.mkOption {
            type = lib.types.attrsOf lib.types.anything;
            default = {};
        };
        list = lib.mkOption {
            type = lib.types.listOf lib.types.anything;
            default = [];
        };
        hm = {
            options = {
                home.packages = list;
                home.sessionVariables = any;
                systemd.user.services = any;
                systemd.user.sessionVariables = any;
                xdg.configFile = any;
                warnings = list;
                assertions = list;
            };
        };
        c =
            (lib.evalModules {
                modules = [
                    hm
                    self.homeManagerModules.spectra-files
                    {
                        _module.args.pkgs = pkgs;
                        programs.spectra.files = {
                            enable = true;
                            settings.nextcloud.client = "MyCloud";
                        };
                    }
                ];
            }).config;
        toml = c.xdg.configFile."spectra/files.toml".source;
        # Its path only: the package is not built for this.
        unit = builtins.unsafeDiscardStringContext c.systemd.user.services.spectra-files.Service.ExecStart;
    in {
        checks.files-home-module = pkgs.runCommand "files-home-module" {} ''
            grep -q 'client = "MyCloud"' ${toml}
            case ${lib.escapeShellArg unit} in */bin/spectra-files\ serve) ;; *) exit 1 ;; esac
            ${lib.optionalString (c.warnings != []) "echo ${lib.escapeShellArg (toString c.warnings)}; exit 1"}
            touch $out
        '';
    };
}
