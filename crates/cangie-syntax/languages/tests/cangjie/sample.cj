package demo

import std.collection.*

/* Outer /* nested */ comment */
@Derive[ToString]
public class Greeter {
    private let name: String

    public init(name: String) {
        this.name = name
    }

    public func greet(count: Int64): Unit {
        let msg = "Hello, ${this.name}! count=${count + 1}"
        let raw = #"raw \n string"#
        let multi = """
            line 1 ${msg}
            """
        println(raw)
        println(multi)
    }
}

main(): Int64 {
    let g = Greeter("Cangjie")
    g.greet(42)
    return 0
}
