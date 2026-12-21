{ config, lib, ... }:
let
  cfg = config.programs.meniscus;
  overlay = lib.filterAttrs (_: v: v != null) {
    inherit (cfg) reducedMotion highContrast reducedTransparency;
  };
in
{
  options.programs.meniscus = {
    enable = lib.mkEnableOption "Meniscus user preference overlay";
    reducedMotion = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Preferred reduced motion setting for the user overlay.";
    };
    highContrast = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Preferred high contrast setting for the user overlay.";
    };
    reducedTransparency = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Preferred reduced transparency setting for the user overlay.";
    };
  };
  config = lib.mkIf (cfg.enable && overlay != { }) {
    xdg.configFile."meniscus/overlay.json".text = builtins.toJSON overlay;
  };
}
