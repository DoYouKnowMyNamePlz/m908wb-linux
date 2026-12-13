set -e
PROJ="/home/derpderpingtonishere/Documents/Default Project/m908wb-linux"
APPDIR="$PROJ/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib" "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/128x128/apps" \
         "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
         "$APPDIR/usr/share/glib-2.0/schemas" \
         "$APPDIR/usr/lib/girepository-1.0"

cp "$PROJ/target/release/m908wb" "$APPDIR/usr/bin/"
cp "$PROJ/target/release/m908wb-gui" "$APPDIR/usr/bin/"
cp "$PROJ/appimage/AppRun" "$APPDIR/AppRun"
cp "$PROJ/appimage/m908wb.desktop" "$APPDIR/usr/share/applications/"
cp "$PROJ/flatpak/io.github.redragon.m908wb.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/io.github.redragon.m908wb.png"
cp "$PROJ/flatpak/io.github.redragon.m908wb.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/io.github.redragon.m908wb.svg"
cp "$PROJ/flatpak/io.github.redragon.m908wb.desktop" "$APPDIR/io.github.redragon.m908wb.desktop"

# Collect all shared libraries needed by the two binaries.
LIBS=$(ldd "$PROJ/target/release/m908wb" "$PROJ/target/release/m908wb-gui" \
  | awk '/=> \// { print $3 } /^\t\// { print $1 }' | grep -v '^/usr/lib/ld-linux' | sort -u)
for lib in $LIBS; do
  case "$lib" in
    /usr/lib/*|/lib/*)
      cp -L "$lib" "$APPDIR/usr/lib/" 2>/dev/null || true
      ;;
  esac
done

# GTK / GLib runtime data: schemas, icon themes, typelibs, loaders, modules.
for d in /usr/share/glib-2.0/schemas /usr/lib/girepository-1.0; do
  [ -d "$d" ] && cp -r "$d"/* "$APPDIR/$d/" 2>/dev/null || true
done
for d in /usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0 /usr/lib/gdk-pixbuf-2.0; do
  if [ -d "$d" ]; then mkdir -p "$APPDIR/usr/lib/gdk-pixbuf-2.0"; cp -r "$d"/* "$APPDIR/usr/lib/gdk-pixbuf-2.0/" 2>/dev/null || true; fi
done
# gtk4 loaders and modules
for d in /usr/lib/gtk-4.0 /usr/lib/x86_64-linux-gnu/gtk-4.0; do
  if [ -d "$d" ]; then mkdir -p "$APPDIR/usr/lib/gtk-4.0"; cp -r "$d"/* "$APPDIR/usr/lib/gtk-4.0/" 2>/dev/null || true; fi
done
# Adwaita icon theme subset (needed for standard icons)
if [ -d /usr/share/icons/Adwaita ]; then
  mkdir -p "$APPDIR/usr/share/icons/Adwaita"
  cp -r /usr/share/icons/Adwaita/index.theme "$APPDIR/usr/share/icons/Adwaita/" 2>/dev/null || true
  for sz in 16x16 22x22 24x24 32x32 48x48 64x64 128x128 symbolic; do
    [ -d "/usr/share/icons/Adwaita/$sz" ] && cp -r "/usr/share/icons/Adwaita/$sz" "$APPDIR/usr/share/icons/Adwaita/" 2>/dev/null || true
  done
fi
# hicolor icon theme index
[ -f /usr/share/icons/hicolor/index.theme ] && cp /usr/share/icons/hicolor/index.theme "$APPDIR/usr/share/icons/hicolor/" 2>/dev/null || true

echo "APPDIR files: $(find "$APPDIR" -type f | wc -l)"
echo "APPDIR size: $(du -sh "$APPDIR" | cut -f1)"
