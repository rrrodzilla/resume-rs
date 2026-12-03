use resume_rs::resume;

fn main() {
    let _ = resume! {
        resume ferris {
            name: "Ferris Crabsworth";

            skill kubernetes { since: 2016-01; }

            role hooli: &mut FullTime {
                title: "Engineer";
                org: "Hooli";
                period: 2010-03..2014-09;
                win "Ran 400 nodes" proves [kubernetes] { metric: 400 nodes; }
            }
        }
    };
}
