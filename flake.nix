{
  description = "onecoat-viewer: a native viewer for xnotes .xnote files that refreshes when the folder changes";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # winit and glutin load these at run time (dlopen), so they go on the library path.
      runtimeLibs = pkgs: with pkgs; [
        libGL libxkbcommon wayland
        (pkgs.libx11 or xorg.libX11) (pkgs.libxcursor or xorg.libXcursor)
        (pkgs.libxrandr or xorg.libXrandr) (pkgs.libxi or xorg.libXi)
      ];
    in {
      packages = forAll (pkgs: rec {
        onecoat-viewer = pkgs.rustPlatform.buildRustPackage {
          pname = "onecoat-viewer";
          version = "0.7.0";
          # Only what the build reads: a cargo build (target/), a README edit or a flake.lock change
          # leaves this the same, so `nix run .` reuses the finished build instead of compiling again.
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests ./assets ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          # The tests (reader, ink, folder tree, watcher) run during the build.
          postInstall = ''
            install -Dm644 assets/onecoat-viewer.desktop $out/share/applications/onecoat-viewer.desktop
            install -Dm644 assets/onecoat-viewer.svg $out/share/icons/hicolor/scalable/apps/onecoat-viewer.svg
            install -Dm644 assets/onecoat-viewer.png $out/share/icons/hicolor/256x256/apps/onecoat-viewer.png
          '';
          postFixup = ''
            wrapProgram $out/bin/onecoat-viewer \
              --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)}
          '';
          meta = {
            description = "Native viewer for xnotes .xnote files";
            mainProgram = "onecoat-viewer";
            license = pkgs.lib.licenses.gpl3Plus;
            platforms = pkgs.lib.platforms.linux;
          };
        };
        default = onecoat-viewer;
      });

      apps = forAll (pkgs: {
        default = { type = "app"; program = "${self.packages.${pkgs.system}.default}/bin/onecoat-viewer"; };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}
