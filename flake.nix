{
  description = "Meniscus design system and NixOS appearance policy";
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    crane.url = "github:ipetkov/crane";
  };
  outputs =
    {
      self,
      nixpkgs,
      crane,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      craneLib = crane.mkLib pkgs;
      source = pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./core
          ./client
          ./ui
          ./gallery
          ./agents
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
      commonArgs = {
        src = source;
        strictDeps = true;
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
      };
      cargoArtifacts = craneLib.buildDepsOnly (
        commonArgs
        // {
          pname = "meniscus-deps";
          version = (builtins.fromTOML (builtins.readFile ./gallery/Cargo.toml)).package.version;
        }
      );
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
      packages.${system}.default = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts;
          pname = "meniscus-gallery";
          version = (builtins.fromTOML (builtins.readFile ./gallery/Cargo.toml)).package.version;
          cargoExtraArgs = "-p meniscus-gallery";
          cargoTestExtraArgs = "--workspace";
          preCheck = ''
            export LD_LIBRARY_PATH="${runtimePath}"
          '';
          postFixup = ''
            wrapProgram "$out/bin/meniscus-gallery" \
              --prefix LD_LIBRARY_PATH : "${runtimePath}" \
              --prefix PATH : "${pkgs.lib.makeBinPath [ pkgs.fontconfig.bin ]}"
          '';
          meta.mainProgram = "meniscus-gallery";
        }
      );
      apps.${system}.default = {
        type = "app";
        meta.description = "Explore Meniscus widgets, materials and typography";
        program = "${self.packages.${system}.default}/bin/meniscus-gallery";
      };
      nixosModules.default = ./module.nix;
      homeManagerModules.default = ./home-manager.nix;
      devShells.${system}.default = pkgs.mkShell {
        LD_LIBRARY_PATH = runtimePath;
        RUSTC_WRAPPER = "sccache";
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
        shellHook = ''
          export SCCACHE_DIR="''${XDG_CACHE_HOME:-$HOME/.cache}/sccache"
        '';
        packages = with pkgs; [
          cargo
          rustc
          clippy
          rustfmt
          sccache
          mold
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
        craneLib.cargoTest (
          commonArgs
          // {
            inherit cargoArtifacts;
            pname = "meniscus-core";
            version = (builtins.fromTOML (builtins.readFile ./core/Cargo.toml)).package.version;
            cargoExtraArgs = "-p meniscus-core";
            MENISCUS_TEST_POLICY = policy false;
            doCheck = true;
          }
        );
    };
}
