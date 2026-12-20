use suitemod_platform_access::catalog::{Feature, Registration as App, StandardRole};
fn feature(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    requires: Option<&'static str>,
) -> Feature {
    Feature {
        id,
        label,
        description,
        requires,
        enabled: true,
    }
}

pub fn applications() -> Vec<App> {
    vec![
        App {
            id: "inventory",
            required: false,
            enabled: true,
            roles: &[StandardRole {
                name: "Stock counter",
                permissions: &["enter inventory", "count stock"],
            }],
            entry: "enter inventory",
            requirements: &[
                ("count stock", "counts"),
                ("approve counts", "approvals"),
                ("transfer stock", "transfers"),
            ],
            label: "Inventory",
            permissions: &[
                "enter inventory",
                "view stock",
                "count stock",
                "approve counts",
                "transfer stock",
                "view unit costs",
            ],
            modules: vec![
                feature(
                    "warehouses",
                    "Warehouses",
                    "Organize locations by site, aisle and bin.",
                    None,
                ),
                feature(
                    "counts",
                    "Stock counts",
                    "Schedule counts and record differences.",
                    Some("warehouses"),
                ),
                feature(
                    "transfers",
                    "Stock transfers",
                    "Move items between storage locations.",
                    Some("warehouses"),
                ),
                feature(
                    "approvals",
                    "Count approvals",
                    "Review discrepancies before adjusting stock.",
                    Some("counts"),
                ),
                Feature {
                    enabled: false,
                    ..feature(
                        "lots",
                        "Lot tracking",
                        "Trace items by batch and supplier.",
                        None,
                    )
                },
                Feature {
                    enabled: false,
                    ..feature(
                        "expiry",
                        "Expiry alerts",
                        "Flag batches approaching their expiry date.",
                        Some("lots"),
                    )
                },
            ],
        },
        App {
            id: "purchasing",
            required: false,
            enabled: true,
            roles: &[
                StandardRole {
                    name: "Receiving clerk",
                    permissions: &["enter purchasing", "receive deliveries"],
                },
                StandardRole {
                    name: "Purchasing manager",
                    permissions: &["enter purchasing", "approve purchases"],
                },
            ],
            entry: "enter purchasing",
            requirements: &[
                ("receive deliveries", "receiving"),
                ("approve purchases", "orders"),
            ],
            label: "Purchasing",
            permissions: &[
                "enter purchasing",
                "receive deliveries",
                "approve purchases",
                "manage suppliers",
            ],
            modules: vec![
                feature(
                    "orders",
                    "Purchase orders",
                    "Prepare and track orders with suppliers.",
                    None,
                ),
                feature(
                    "receiving",
                    "Receiving",
                    "Record deliveries against orders.",
                    Some("orders"),
                ),
            ],
        },
        App {
            id: "shipping",
            required: false,
            enabled: true,
            roles: &[StandardRole {
                name: "Order packer",
                permissions: &["enter shipping", "pack orders"],
            }],
            entry: "enter shipping",
            requirements: &[("pack orders", "packing")],
            label: "Shipping",
            permissions: &["enter shipping", "pack orders", "dispatch orders"],
            modules: vec![feature(
                "packing",
                "Packing",
                "Prepare orders for dispatch.",
                None,
            )],
        },
        App {
            id: "returns",
            required: false,
            enabled: false,
            roles: &[],
            entry: "enter returns",
            requirements: &[("process returns", "intake")],
            label: "Returns",
            permissions: &["enter returns", "process returns"],
            modules: vec![feature(
                "intake",
                "Return intake",
                "Register returned items.",
                None,
            )],
        },
    ]
}
