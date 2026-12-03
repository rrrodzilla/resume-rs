A skill is never proved.

No win in any version of the resume proves this skill, so nothing backs it.
An `unsafe win` does not count.

This warns:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    skill rust;
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
    }
}
```

This is fine:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    skill rust;
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
        win "Cut latency" proves [rust] { metric: 40%; }
    }
}
```
