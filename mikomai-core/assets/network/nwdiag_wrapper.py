import sys
import types

_PATCHES_APPLIED = False


def apply_compat_patches():
    """Apply Python 3.12+ and Pillow >= 10 compatibility shims explicitly."""
    global _PATCHES_APPLIED
    if _PATCHES_APPLIED:
        return

    # Ensure pkg_resources shim for Python 3.12+ / setuptools >= 70
    try:
        import pkg_resources  # noqa: F401
    except ImportError:
        try:
            import importlib.metadata as importlib_metadata

            shim = types.ModuleType("pkg_resources")

            def iter_entry_points(group, name=None):
                eps = importlib_metadata.entry_points()
                if hasattr(eps, "select"):
                    matched = eps.select(group=group)
                else:
                    matched = eps.get(group, [])
                if name:
                    matched = [ep for ep in matched if ep.name == name]
                return matched

            shim.iter_entry_points = iter_entry_points
            shim.resource_filename = lambda package, resource: ""
            shim.resource_string = lambda package, resource: b""
            shim.Requirement = type(
                "Requirement", (), {"parse": staticmethod(lambda s: s)}
            )
            sys.modules["pkg_resources"] = shim
        except Exception as error:
            raise RuntimeError(
                f"Failed to register pkg_resources compatibility shim: {error}"
            ) from error

    # Monkey-patch FreeTypeFont.getsize for Pillow >= 10 compatibility
    try:
        from PIL import ImageFont

        if not hasattr(ImageFont.FreeTypeFont, "getsize"):

            def getsize(self, text, *args, **kwargs):
                bbox = self.getbbox(text, *args, **kwargs)
                if bbox is None:
                    return (0, 0)
                return (bbox[2] - bbox[0], bbox[3] - bbox[1])

            ImageFont.FreeTypeFont.getsize = getsize
    except Exception as error:
        raise RuntimeError(
            f"Failed to patch Pillow ImageFont.FreeTypeFont.getsize: {error}"
        ) from error

    _PATCHES_APPLIED = True


if __name__ == "__main__":
    apply_compat_patches()
    from nwdiag.command import main

    sys.exit(main())
