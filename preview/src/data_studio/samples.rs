//! Curated sample datasets for instant one-click exploration in Data Studio.

/// Sample dataset descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioSample {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub content: &'static str,
}

pub const SAMPLES: &[StudioSample] = &[
    StudioSample {
        id: "saas-csv",
        label: "SaaS Revenue (CSV)",
        hint: "Multi-series monthly MRR, Expansion & OpEx",
        content: "\
Month,MRR,Expansion,OpEx
2026-01,124000,18000,72000
2026-02,138000,22500,75000
2026-03,152000,26000,79000
2026-04,169000,31000,82000
2026-05,184000,35500,86000
2026-06,205000,41000,90000
2026-07,228000,46500,94000
2026-08,249000,52000,98000",
    },
    StudioSample {
        id: "world-arr-csv",
        label: "WorldMap ARR (CSV)",
        hint: "Auto-maps Country / ISO2 codes onto 177-country Choropleth WorldMap",
        content: "\
Country,ARR_USD,Customers
US,52400,410
DE,8400,92
GB,7100,84
JP,4900,58
SG,2850,41
IN,2100,67
AU,1950,35
MY,1450,48
UAE,1250,24
BR,980,31
ID,680,29
PK,420,26
CA,4100,52
FR,3600,44",
    },
    StudioSample {
        id: "geo-markers-csv",
        label: "WorldMap Markers (CSV)",
        hint: "Auto-maps Lat/Lon coordinates and status onto proportional MapMarkers",
        content: "\
Node,Lat,Lon,Requests,Status
Kuala Lumpur,3.14,101.69,11200,Healthy
Singapore,1.35,103.82,14800,Healthy
Tokyo,35.68,139.69,12400,Healthy
Frankfurt,50.11,8.68,13900,Healthy
London,51.51,-0.13,10600,Degraded
Virginia,39.04,-77.49,18200,Healthy
Sao Paulo,-23.55,-46.63,4900,Outage
Sydney,-33.87,151.21,6700,Healthy",
    },
    StudioSample {
        id: "ohlc-csv",
        label: "OHLC Candles (CSV)",
        hint: "Auto-maps Open/High/Low/Close to Candlestick",
        content: "\
Date,Open,High,Low,Close
2026-02-02,142.0,148.5,139.5,146.8
2026-02-03,146.8,151.2,144.0,149.4
2026-02-04,149.4,152.0,143.2,145.1
2026-02-05,145.1,150.8,144.5,150.2
2026-02-06,150.2,157.6,149.0,156.3
2026-02-09,156.3,160.4,152.1,154.0
2026-02-10,154.0,162.5,153.4,161.8
2026-02-11,161.8,166.0,158.9,164.5
2026-02-12,164.5,167.2,159.0,160.2
2026-02-13,160.2,169.4,159.6,168.7",
    },
    StudioSample {
        id: "waterfall-csv",
        label: "P&L Waterfall (CSV)",
        hint: "Signed deltas + Subtotal/Total anchors",
        content: "\
Step,Delta,Type
Gross Revenue,240000,delta
Discounts,-14000,delta
Refunds,-6500,delta
Gross Profit,0,subtotal
Cloud Infra,-38000,delta
Payroll,-82000,delta
Marketing,-24500,delta
Net Profit,0,total",
    },
    StudioSample {
        id: "mix-json",
        label: "Product Mix (JSON)",
        hint: "JSON array-of-objects for Bar, Donut or Radar",
        content: r#"[
  {"channel": "Direct Web", "revenue": 420, "orders": 185},
  {"channel": "Mobile App", "revenue": 365, "orders": 210},
  {"channel": "POS Retail", "revenue": 290, "orders": 164},
  {"channel": "Marketplace", "revenue": 195, "orders": 112},
  {"channel": "B2B Wholesale", "revenue": 260, "orders": 48}
]"#,
    },
];
