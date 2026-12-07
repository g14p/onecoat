{
  description = "onecoat-viewer: a native viewer for xnotes .xnote files that refreshes when the folder changes";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # Builds the dependencies once as their own package, so a change to OneCoat's code only
    # compiles OneCoat again (https://crane.dev).
    crane.url = "github:ipetkov/crane";
  };

  outputs = { self, nixpkgs, crane }:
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
      packages = forAll (pkgs:
        let
          craneLib = crane.mkLib pkgs;
          common = {
            # Only what the build reads: a cargo build (target/), a README edit or a flake.lock
            # change leaves this the same, so `nix run .` reuses the finished build.
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests ./assets ./LICENSE ./THIRD-PARTY-NOTICES.txt ./fonts ./video_urls.json ];
            };
            strictDeps = true;
          };
          # Built with Cargo's profile [profile]: "release" (optimized, the default) or "dev"
          # (a debug build: compiles faster, runs slower, pencil most of all).
          build = profile:
            let
              # (Left out for release, so the release build stays the one already built.)
              # The debug build keeps only line numbers as debug info: full debug info makes each
              # test program about 470 MB, some 20 GB while the tests are built (INTENTIONS 55).
              withProfile = common // pkgs.lib.optionalAttrs (profile != "release") { CARGO_PROFILE = profile; CARGO_PROFILE_DEV_DEBUG = "line-tables-only"; };
              # Every crate in Cargo.lock, built once; rebuilt only when Cargo.lock changes.
              cargoArtifacts = craneLib.buildDepsOnly withProfile;
            in
          # Name and version come from Cargo.toml. The tests (reader, ink, sync, folder tree,
          # watcher) run during the build.
          craneLib.buildPackage (withProfile // {
            inherit cargoArtifacts;
            # Neovim: the Markdown mode's editor (INTENTIONS 62); its tests run with it.
            nativeBuildInputs = [ pkgs.makeWrapper pkgs.neovim ];
            ONECOAT_NVIM = "${pkgs.neovim}/bin/nvim";
            postInstall = ''
              install -Dm644 LICENSE $out/share/doc/onecoat-viewer/LICENSE
              mkdir -p $out/share/onecoat-viewer && cp -r fonts $out/share/onecoat-viewer/fonts
              install -Dm644 THIRD-PARTY-NOTICES.txt $out/share/doc/onecoat-viewer/THIRD-PARTY-NOTICES.txt
              install -Dm644 assets/onecoat-viewer.desktop $out/share/applications/onecoat-viewer.desktop
              install -Dm644 assets/onecoat-viewer.svg $out/share/icons/hicolor/scalable/apps/onecoat-viewer.svg
              install -Dm644 assets/onecoat-viewer.png $out/share/icons/hicolor/256x256/apps/onecoat-viewer.png
            '';
            postFixup = ''
              wrapProgram $out/bin/onecoat-viewer \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)} \
                --set-default ONECOAT_NVIM ${pkgs.neovim}/bin/nvim
            '';
            meta = {
              description = "Native viewer for xnotes .xnote files";
              mainProgram = "onecoat-viewer";
              license = pkgs.lib.licenses.gpl3Plus;
              platforms = pkgs.lib.platforms.linux;
            };
          });
        in rec {
          onecoat-viewer = build "release";
          # `nix run .#debug`: the same program as a debug build.
          debug = build "dev";
          default = onecoat-viewer;
        });

      apps = forAll (pkgs: {
        default = { type = "app"; program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/bin/onecoat-viewer"; };
        debug = { type = "app"; program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.debug}/bin/onecoat-viewer"; };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}
