{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-26.11";
    naersk = {
      url = "github:nix-community/naersk";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      ...
    }@inputs:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ (import rust-overlay) ];
      };
      naersk = pkgs.callPackage inputs.naersk { };
      wasm-bindgen = pkgs.wasm-bindgen-cli_0_2_126;
      name = "lari-web";
    in
    {
      packages.${system} = {
        lari-web-wasm = naersk.buildPackage {
          src = ./.;

          CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/lld";
          cargoBuildOptions =
            opts:
            opts
            ++ [
              "--package lari-web"
              "--target wasm32-unknown-unknown"
            ];
        };

        default = pkgs.stdenv.mkDerivation {
          inherit system name;
          version = (pkgs.lib.importTOML ./Cargo.toml).workspace.package.version;
          builder = "${pkgs.bash}/bin/bash";
          args = [
            (pkgs.writeScript "builder.sh" ''
              PATH="$PATH:${pkgs.coreutils}/bin"

              mkdir -p "$out"
              "${wasm-bindgen}/bin/wasm-bindgen" \
                --no-typescript \
                --target=web \
                --out-dir "$out" \
                --out-name index \
                "${self.packages.${system}.lari-web-wasm}/bin/lari-web.wasm"
              cp ${./crates/web/index.html} "$out/index.html"
            '')
          ];
        };
      };

      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          lld
          (rust-bin.selectLatestNightlyWith (
            toolchain:
            toolchain.default.override {
              extensions = [ "rust-src" ];
              targets = [ "wasm32-unknown-unknown" ];
            }
          ))
        ];
      };
    };
}
