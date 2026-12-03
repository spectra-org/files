{
    # The files app: service, CLI, window, picker and portal; its
    # home-manager module (with or without the shell's), the NixOS portal
    # module; the key engine's probe in qs.
    flake.lib.docs.fragments.files = ../../docs;
    flake.homeManagerModules = rec {
        default = {imports = [../home];};
        spectra-files = default;
    };
    flake.nixosModules = rec {
        default = {imports = [../nixos];};
        spectra-files = default;
    };
    perSystem = {
        config,
        inputs',
        lib,
        pkgs,
        ...
    }: let
        kit = inputs'.kit.packages.spectra-qml-kit;
        tree = pkgs.callPackage ../linked.nix {spectra-qml-kit = kit;} (lib.fileset.toSource {
            root = ../..;
            fileset = lib.fileset.unions [../../shell ../../tools/files-keys-test ../../links.txt];
        });
    in {
        packages.spectra-files = pkgs.callPackage ../package.nix {
            inherit (config.packages) spectra-workspace;
            spectra-qml-kit = kit;
        };
        checks.files-keys-test =
            pkgs.runCommand "files-keys-test" {
                nativeBuildInputs = with pkgs; [bash coreutils gnugrep gnused quickshell];
                LANG = "C.UTF-8";
                FONTCONFIG_FILE = pkgs.makeFontsConf {fontDirectories = [];};
            } ''
                export HOME=$TMPDIR
                bash ${tree}/tools/files-keys-test/run.sh
                touch $out
            '';
    };
}
