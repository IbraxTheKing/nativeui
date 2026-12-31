# Module Graphiques

`nativeui-charts` : lignes, aires, barres et barres empilées, avec bulle au survol, clavier et description pour les lecteurs d'écran.

```toml
[dependencies]
nativeui-charts = { git = "https://github.com/IbraxTheKing/nativeui", tag = "{version}" }
```

```rust,no_run
use nativeui::prelude::*;
use nativeui_charts::{Chart, ChartKind, Series};

let chart = Chart::new(ChartKind::Bars, "Ventes par trimestre");
chart.set_labels(["T1", "T2", "T3", "T4"]);
chart.set_series([
    Series::new("2025", [12.0, 18.0, 9.0, 22.0]),
    Series::with_gaps("2026", [Some(15.0), None, Some(14.0), Some(27.0)]),
]);
chart.set_format(|v| format!("{v:.0} k€"));
chart.current().observe(|i| println!("colonne visée : {i:?}"));
```

Les couleurs se règlent dans un [thème](../../guides/themes.md#rendre-un-composant-réglable), de `--chart-1` à `--chart-8`. `drawing` rend le graphique en `Drawing`, pour l'imprimer.
