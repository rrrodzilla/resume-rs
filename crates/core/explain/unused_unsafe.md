An `unsafe win` has a metric.

It has the number that makes a win safe.

This warns:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
        unsafe win "Cut latency" { metric: 40%; }
    }
}
```

This is fine:

```resume
resume ferris {
    name: "Ferris Crabsworth";
    role acme: &mut FullTime {
        title: "Engineer";
        org: "Acme";
        period: 2020-01..2023-01;
        win "Cut latency" { metric: 40%; }
    }
}
```
