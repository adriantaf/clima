# Meteocons — color weather artwork

The SVG files in this directory are the **fill** style from
[Meteocons](https://meteocons.com/), hand-crafted by Bas Milius.

- Source: https://github.com/basmilius/meteocons
- Package: `@meteocons/svg-static`
- License: MIT (see `LICENSE` in this directory)
- Copyright: 2020-present Bas Milius

They are embedded in the Clima binary at build time and mapped to WMO weather
codes in `src/ui/icons.rs`. Only the icons used by the application are vendored
here.
