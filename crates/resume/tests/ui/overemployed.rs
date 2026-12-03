use resume_rs::resume;

fn main() {
    let _ = resume! {
        resume ferris {
            name: "Ferris Crabsworth";
            as_of: 2026-12;

            skill rust;

            role acme: &mut FullTime {
                title: "Staff Engineer";
                org: "Acme";
                period: 2021-08..present;
                win "Cut p99 latency by 40%" proves [rust] { metric: 40%; }
            }

            role globex: &mut FullTime {
                title: "Principal Engineer";
                org: "Globex";
                period: 2024-01..2025-06;
                win "Shipped 12 services" proves [rust] { metric: 12 services; }
            }
        }
    };
}
