{
  description = "R-suite application template built with meniscus-ui and gpui";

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
      pkgs = import nixpkgs { inherit system; };
      craneLib = crane.mkLib pkgs;
      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      pname = cargoToml.package.name;
      version = cargoToml.package.version;

      runtimeLibs = with pkgs; [
        fontconfig
        libGL
        libxkbcommon
        vulkan-loader
        wayland
      ];

      commonArgs = {
        src = craneLib.cleanCargoSource ./.;
        strictDeps = true;

        nativeBuildInputs = with pkgs; [
          clang
          cmake
          pkg-config
        ];

        buildInputs = runtimeLibs;
      };

      cargoArtifacts = craneLib.buildDepsOnly commonArgs;

      app = craneLib.buildPackage (
        commonArgs
        // {
          inherit cargoArtifacts pname version;
          meta.mainProgram = pname;
        }
      );
    in
    {
      packages.${system}.default = app;

      apps.${system}.default = {
        type = "app";
        program = "${app}/bin/${pname}";
      };

      overlays.default = final: _prev: {
        ${pname} = self.packages.${final.stdenv.hostPlatform.system}.default;
      };

      devShells.${system}.default = craneLib.devShell {
        packages = with pkgs; [
          cargo
          clang
          clippy
          cmake
          mold
          pkg-config
          rustc
          rustfmt
          sccache
        ] ++ runtimeLibs;

        RUSTC_WRAPPER = "sccache";
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;

        shellHook = ''
          export SCCACHE_DIR="''${XDG_CACHE_HOME:-$HOME/.cache}/sccache"
        '';
      };
    };
}
