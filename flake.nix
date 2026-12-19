{
  description = "Meniscus design system and NixOS appearance policy";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs =
    { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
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
      nixosModules.default = ./module.nix;
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          cargo
          rustc
          clippy
          rustfmt
          nixfmt
          pkg-config
          cmake
          clang
          fontconfig
          freetype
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
        pkgs.rustPlatform.buildRustPackage {
          pname = "meniscus-core";
          version = (builtins.fromTOML (builtins.readFile ./core/Cargo.toml)).package.version;
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          cargoLock.outputHashes."gpui-pre-0.3.11" = "sha256-DWOepylGcbeEQe+wYIbwlYz11hFwyR43jgEmz4cT6v4=";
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
