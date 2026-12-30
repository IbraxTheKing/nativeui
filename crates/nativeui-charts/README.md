# nativeui-charts

Graphiques pour [NativeUI](https://github.com/IbraxTheKing/nativeui) : courbes,
aires, barres groupées ou empilées.

```rust
use nativeui_charts::{Chart, ChartKind, Series};

let chart = Chart::new(ChartKind::Bars, "Ventes par trimestre");
chart.set_labels(["T1", "T2", "T3", "T4"]);
chart.set_series([Series::new("2025", [120.0, 180.0, 150.0, 210.0])]);
page.add_widget(&chart);
```

Un seul axe des valeurs, une légende dès deux séries, une bulle au survol. Les
flèches du clavier parcourent les points, et un lecteur d'écran entend la même
chose. `Chart::drawing` donne le même dessin pour l'imprimer.

Huit séries ont leur couleur ; au-delà, regrouper les plus petites.
