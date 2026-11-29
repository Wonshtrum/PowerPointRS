## The Powerpoint VM
```rs
struct VM<const N: usize> {
    t: [bool; N],
    v: [bool; N],
    m: [[[bool; N]; 4]; N],
}

impl<const N: usize> VM<N> {
    fn run(&mut self) {
        while let Some(k) = (0..N).find(|&i| self.t[i] && self.v[i]) {
            let [a, b, c, d] = &self.m[k];
            for i in 0..N {
                self.t[i] = (self.t[i] & a[i]) | b[i];
                self.v[i] = (self.v[i] & c[i]) | d[i];
            }
        }
    }
}
```
[preview](https://htmlpreview.github.io/?https://github.com/Wonshtrum/PowerPointRS/blob/master/server/index.html)
