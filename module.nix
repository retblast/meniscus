{ config, lib, ... }:
let
  cfg = config.programs.meniscus;
  policy = lib.filterAttrs (_: v: v != null) {
    inherit (cfg) reducedMotion highContrast reducedTransparency;
  };
in
{
  options.programs.meniscus = {
    reducedMotion = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Set reduced motion for all users. Leave unset to allow local changes.";
    };
    highContrast = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Set high contrast for all users. Leave unset to allow local changes.";
    };
    reducedTransparency = lib.mkOption {
      type = lib.types.nullOr lib.types.bool;
      default = null;
      description = "Set reduced transparency for all users. Leave unset to allow local changes.";
    };
  };
  config = lib.mkIf (policy != { }) {
    environment.etc."meniscus/policy.json".text = builtins.toJSON policy;
  };
}
