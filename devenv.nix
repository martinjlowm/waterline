{
  pkgs,
  inputs,
  ...
}: let
  # The Rust release that the pinned Verus was built against. The app itself is
  # compiled by `languages.rust`, so the two versions move independently.
  verus = pkgs.callPackage ./nix/verus.nix {
    rustToolchain = (inputs.rust-overlay.lib.mkRustBin {} pkgs).stable."1.100.1".minimal.override {
      extensions = ["rustc-dev" "llvm-tools"];
    };
  };
in {
  packages = [
    pkgs.git
    pkgs.just
    verus
    # Trunk drives cargo, wasm-bindgen and wasm-opt.
    pkgs.trunk
    pkgs.wasm-bindgen-cli
    pkgs.binaryen
    pkgs.nodejs_24
    pkgs.yarn
  ];

  languages.rust = {
    enable = true;
    channel = "stable";
    targets = ["wasm32-unknown-unknown"];
  };

  # Exports the two public identifiers that .env.example names.
  dotenv.enable = true;
  dotenv.disableHint = true;

  treefmt = {
    enable = true;
    config.imports = [./treefmt.nix];
  };

  git-hooks.hooks.treefmt.enable = true;
}
