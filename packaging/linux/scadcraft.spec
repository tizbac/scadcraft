Name:           scadcraft
Version:        %{_scadcraft_version}
Release:        1
Summary:        OpenSCAD-compatible solid modeling in pure Rust
License:        MIT OR Apache-2.0
URL:            https://github.com/tizbac/scadcraft
BuildArch:      x86_64
AutoReqProv:    no
Requires:       glibc
Requires:       libgcc

%description
SCADCraft e' un modellatore solido compatibile con OpenSCAD, scritto in Rust
puro, con interfaccia desktop egui, versione web e strumento CLI.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a %{_scadcraft_root}/. %{buildroot}/

%files
/usr/bin/scadcraft
/usr/bin/scadcraft-desktop
/usr/share/applications/scadcraft.desktop
/usr/share/icons/hicolor/scalable/apps/scadcraft.svg
/usr/share/icons/hicolor/256x256/apps/scadcraft.png
/usr/share/doc/scadcraft/README.md
/usr/share/doc/scadcraft/LICENSE-MIT
/usr/share/doc/scadcraft/LICENSE-APACHE
/usr/share/doc/scadcraft/NOTICE.md
/usr/share/doc/scadcraft/examples
