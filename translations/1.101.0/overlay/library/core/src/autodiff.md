这个模块提供自动微分（automatic differentiation，让程序自动算出导数）的支持。要想确切了解
`autodiff_forward` 和 `autodiff_reverse` 这两个宏有什么区别，以及怎样
使用它们，请看它们各自的文档。

## <a id="general-usage"></a>一般用法

自动微分宏几乎可以用在所有函数定义上，示例见下文。
它们可以用在参数为结构体（把相关数据放在一起的类型）、数组、切片（连续的一段数据）、向量、元组等的函数上。

同一个函数上可以套用多个自动微分宏。举个例子，这样可以
方便地分别计算关于 `x` 和 `y` 的偏导数（把其他变量看成不变，只看某一个变量变化时函数值的变化率）：
```rust,ignore (optional component)
#[autodiff_forward(dsquare1, Dual, Const, Dual)]
#[autodiff_forward(dsquare2, Const, Dual, Dual)]
#[autodiff_forward(dsquare3, Active, Active, Active)]
fn square(x: f64, y: f64) -> f64 {
  x * x + 2.0 * y
}
```

我们也支持对带泛型参数（不限定某一种具体类型）的函数做自动微分：
```rust,ignore (optional component)
#[autodiff_forward(generic_derivative, Duplicated, Active)]
fn generic_f<T: std::ops::Mul<Output = T> + Copy>(x: &T) -> T {
 x * x
}
```

或者对嵌套函数（定义在另一个函数里面的函数）做自动微分：
```rust,ignore (optional component)
fn outer(x: f64) -> f64 {
  #[autodiff_forward(inner_derivative, Dual, Const)]
  fn inner(y: f64) -> f64 {
    y * y
  }
  inner_derivative(x, 1.0)
}

fn main() {
    assert_eq!(outer(3.14), 6.28);
}
```
生成的函数和被求导的那个函数处在同一个作用域（名字能被使用的范围）里，
可访问性（private 私有 / pub 公开）也和它相同。

## <a id="traits-and-impls"></a>trait（接口）和 impl（实现）
自动微分宏可以和 trait 以多种方式组合使用：
```rust,ignore (optional component)
struct Foo {
    a: f64,
}

trait MyTrait {
    #[autodiff_reverse(df, Const, Active, Active)]
    fn f(&self, x: f64) -> f64;
}

impl MyTrait for Foo {
    fn f(&self, x: f64) -> f64 {
        x.sin()
    }
}

fn main() {
    let foo = Foo { a: 3.0f64 };
    assert_eq!(foo.f(2.0), 2.0_f64.sin());
    assert_eq!(foo.df(2.0, 1.0).1, 2.0_f64.cos());
}
```
在这种情况下，`df` 就是提供这个 trait 的库所给出的默认实现。
实现了 `MyTrait` 的用户接着可以决定：是沿用默认实现，也就是
`df` 的那个实现，还是用自定义的实现覆盖它，这相当于给出了“自定义的导数”。

另一方面，由任意一个自动微分宏生成的函数，也可以拿来满足某个
trait 的实现要求：
```rust,ignore (optional component)
struct Foo {
    a: f64,
}

trait MyTrait {
    fn f(&self, x: f64) -> f64;
    fn df(&self, x: f64, seed: f64) -> (f64, f64);
}

impl MyTrait for Foo {
    #[autodiff_reverse(df, Const, Active, Active)]
    fn f(&self, x: f64) -> f64 {
        self.a * 0.25 * (x * x - 1.0 - 2.0 * x.ln())
    }
}
```

不带 trait 的普通 `impl` 块（实现块）也支持。这时如果想对被实现的那个结构体本身求导，
就需要用一个“影子结构体”（shadow struct），里面存放结构体各个字段的
导数：

```rust,ignore (optional component)
struct OptProblem {
    a: f64,
    b: f64,
}

impl OptProblem {
    #[autodiff_reverse(d_objective, Duplicated, Duplicated, Duplicated)]
    fn objective(&self, x: &[f64], out: &mut f64) {
        *out = self.a + x[0].sqrt() * self.b
    }
}
fn main() {
    let p = OptProblem { a: 1., b: 2. };
    let mut p_shadow = OptProblem { a: 0., b: 0. };
    let mut dx = [0.0];
    let mut out = 0.0;
    let mut dout = 1.0;

    p.d_objective(&mut p_shadow, &x, &mut dx, &mut out, &mut dout);
}
```

## <a id="higher-order-derivatives"></a>高阶导数
最后，还可以生成高阶导数（例如黑塞矩阵（Hessian），由二阶偏导数排成的矩阵），办法是
通过一层薄薄的包装函数，把自动微分宏套到一个已经由自动微分宏生成的函数上。
下面的例子是在 Reverse（反向）模式的外面再套一层 Forward（前向）模式

```rust,ignore (optional component)
#[autodiff_reverse(df, Duplicated, Duplicated)]
fn f(x: &[f64;2], y: &mut f64) {
  *y = x[0] * x[0] + x[1] * x[0]
}

#[autodiff_forward(h, Dual, Dual, Dual, Dual)]
fn wrapper(x: &[f64;2], dx: &mut [f64;2], y: &mut f64, dy: &mut f64) {
  df(x, dx, y, dy);
}

fn main() {
    let mut y = 0.0;
    let x = [2.0, 2.0];

    let mut dy = 0.0;
    let mut dx = [1.0, 0.0];

    let mut bx = [0.0, 0.0];
    let mut by = 1.0;
    let mut dbx = [0.0, 0.0];
    let mut dby = 0.0;
    h(&x, &mut dx, &mut bx, &mut dbx, &mut y, &mut dy, &mut by, &mut dby);
    assert_eq!(&dbx, [2.0, 1.0]);
}
```

## <a id="current-limitations"></a>目前的限制：

- 目前不支持对参数类型是 `dyn Trait`（trait 对象）的函数求导。
- 还不支持没有开启 `lto="fat"` 的构建。
- 以调试模式（debug mode）构建时，目前更容易编译失败。
