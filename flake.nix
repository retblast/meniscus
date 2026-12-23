{
  description = "Meniscus design system and NixOS appearance policy";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs =
    { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      source = pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./core
          ./client
          ./ui
          ./gallery
          ./docs/mocks/kit/tokens.css
          ./docs/mocks/kit/galaxy.png
        ];
      };
      runtimePath = pkgs.lib.makeLibraryPath (
        with pkgs;
        [
          fontconfig
          freetype
          libdrm
          libgcc
          libx11
          libxcb
          libxkbcommon
          mesa
          openssl
          vulkan-loader
          wayland
        ]
      );
      cargoLock = {
        lockFile = ./Cargo.lock;
        outputHashes = {
          "gpui-0.3.0" = "sha256-XtFrLGfNM8Ma+Bf18Id7/4ccDeaQrBk5g3krMs6fYKk=";
          "zed-font-kit-0.14.1-zed" = "sha256-KXygi0olNQi5yM8eaJVykNDtbPMDjT+cWPBF8UrtXR4=";
          "wasm_thread-0.3.3" = "sha256-+lRLCIk0S6Y5ORYjDKsYYHia2FtoSoh+rWkQh7mnPBE=";
        };
      };
      etc =
        settings:
        (nixpkgs.lib.nixosSystem {
          inherit system;
          modules = [
            ./module.nix
            {
              programs.meniscus = settings;
              system.stateVersion = "26.11";
            }
          ];
        }).config.environment.etc;
      policy = value: (etc { reducedMotion = value; })."meniscus/policy.json".text;
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = "meniscus-gallery";
        version = (builtins.fromTOML (builtins.readFile ./gallery/Cargo.toml)).package.version;
        src = source;
        inherit cargoLock;
        nativeBuildInputs = with pkgs; [
          pkg-config
          cmake
          clang
          makeWrapper
        ];
        buildInputs = with pkgs; [
          fontconfig
          freetype
          libdrm
          libx11
          libxcb
          libxkbcommon
          openssl
          vulkan-loader
          wayland
        ];
        cargoBuildFlags = [
          "-p"
          "meniscus-gallery"
        ];
        cargoTestFlags = [ "--workspace" ];
        preCheck = ''
          export LD_LIBRARY_PATH="${runtimePath}"
        '';
        postFixup = ''
          wrapProgram "$out/bin/meniscus-gallery" \
            --prefix LD_LIBRARY_PATH : "${runtimePath}" \
            --prefix PATH : "${pkgs.lib.makeBinPath [ pkgs.fontconfig.bin ]}"
        '';
        meta.mainProgram = "meniscus-gallery";
      };
      apps.${system}.default = {
        type = "app";
        meta.description = "Explore Meniscus widgets, materials and typography";
        program = "${self.packages.${system}.default}/bin/meniscus-gallery";
      };
      nixosModules.default = ./module.nix;
      homeManagerModules.default = ./home-manager.nix;
      devShells.${system}.default = pkgs.mkShell {
        LD_LIBRARY_PATH = runtimePath;
        packages = with pkgs; [
          cargo
          rustc
          clippy
          rustfmt
          nixfmt
          cage
          grim
          wtype
          nodejs
          imagemagick
          python3
          fontconfig.bin
          pkg-config
          cmake
          clang
          fontconfig
          freetype
          libx11
          libxcb
          libxkbcommon
          wayland
          openssl
          vulkan-loader
        ];
      };
      checks.${system}.core =
        assert !(etc { } ? "meniscus/policy.json");
        assert builtins.fromJSON (policy true) == { reducedMotion = true; };
        assert builtins.fromJSON (policy false) == { reducedMotion = false; };
        assert
          builtins.fromJSON (
            (etc {
              highContrast = true;
              reducedTransparency = false;
            })."meniscus/policy.json".text
          ) == {
            highContrast = true;
            reducedTransparency = false;
          };
        pkgs.rustPlatform.buildRustPackage {
          pname = "meniscus-core";
          version = (builtins.fromTOML (builtins.readFile ./core/Cargo.toml)).package.version;
          src = source;
          inherit cargoLock;
          cargoBuildFlags = [
            "-p"
            "meniscus-core"
          ];
          cargoTestFlags = [
            "-p"
            "meniscus-core"
          ];
          MENISCUS_TEST_POLICY = policy false;
          doCheck = true;
        };
    };
}
