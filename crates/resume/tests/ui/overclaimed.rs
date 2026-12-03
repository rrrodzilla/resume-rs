use resume_rs::resume;

fn main() {
    let _ = resume! {
        resume ferris {
            name: "Ferris Crabsworth";
            as_of: 2026-12;

            skill rust { claim: 8 years; }

            role acme: &mut FullTime {
                title: "Staff Engineer";
                org: "Acme";
                period: 2021-08..present;
                win "Cut p99 latency by 40%" proves [rust, tokio] { metric: 40%; }
                win "Transformed engineering culture";
            }
        }
    };
}
