{pkgs, ...}: {
  programs.alejandra.enable = true;
  programs.shfmt.enable = true;
  programs.rustfmt.enable = true;
  programs.taplo.enable = true;

  programs.biome = {
    enable = true;
    settings = {
      formatter = {
        enabled = true;
        indentStyle = "space";
        indentWidth = 2;
        lineWidth = 100;
      };
      linter = {
        enabled = true;
        rules.recommended = true;
      };
      javascript.formatter = {
        quoteStyle = "single";
        trailingCommas = "all";
      };
    };
    validate.schema = "${pkgs.biome.src}/packages/@biomejs/biome/configuration_schema.json";
  };

  settings.global.excludes = [
    "*.lock"
    ".devenv/**"
    ".direnv/**"
    "node_modules/**"
    "target/**"
    "app/dist/**"
    # Third-party data, kept byte for byte as `just data` writes it.
    "data/**"
    ".github/workflows/**"
  ];
}
