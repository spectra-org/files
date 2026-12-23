# The tools of tools/files-live/dnd.sh, from this flake's nixpkgs:
#   nix-build tools/files-live/dnd/env.nix --arg flake ./. -o <out>/env
#   <out>/env/bin/dnd-env <cmd…>   (PATH, typelibs and paths set)
{flake}: let
    f = builtins.getFlake (toString flake);
    p = f.inputs.nixpkgs.legacyPackages.x86_64-linux;
    py = p.python3.withPackages (ps: [ps.pygobject3 ps.pywayland]);
    gi = p.lib.makeSearchPath "lib/girepository-1.0" (with p; [gtk4 gtk3 atk glib.out gobject-introspection pango.out gdk-pixbuf harfbuzz graphene cairo]);
in
    p.writeShellScriptBin "dnd-env" ''
        export PATH=${p.lib.makeBinPath (with p; [labwc wlr-randr grim py dbus wl-clipboard])}:$PATH
        export GI_TYPELIB_PATH=${gi}
        export DND_VPTR_XML=${p.wlr-protocols}/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml
        export DND_XDP=${p.xdg-desktop-portal}/libexec
        export XDG_DATA_DIRS=${p.adwaita-icon-theme}/share:${p.gtk4}/share/gsettings-schemas/${p.gtk4.name}:${p.gtk3}/share/gsettings-schemas/${p.gtk3.name}:''${XDG_DATA_DIRS:-}
        exec "$@"
    ''
