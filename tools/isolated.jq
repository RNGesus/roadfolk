# Casket 0.1.0 action. The host provides LLVM 22 and the platform headers
# and libraries, not a hermetic sysroot. No host environment is inherited.
{
  roots: [
    {name:"tool", kind:"read", source:$tool},
    {name:"src", kind:"read", source:$src},
    {name:"work", kind:"copy", source:"src"},
    {name:"deps", kind:"read", source:$pkgs},
    {name:"packages", kind:"copy", source:"deps"},
    {name:"usr", kind:"read", source:"/usr", at:"/usr"},
    {name:"lib", kind:"read", source:"/usr/lib", at:"/lib"},
    {name:"ld", kind:"read", source:"/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2", at:"/lib64/ld-linux-x86-64.so.2"},
    {name:"tmp", kind:"empty", at:"/tmp"},
    {name:"home", kind:"empty"},
    {name:"out", kind:"output"}
  ],
  cwd: {root:"work"},
  argv: (if $mode == "desktop" then [
    {root:"tool",suffix:"blood"}, {text:"build"}, {text:"native.main"},
    {text:"--release"}, {text:"--frozen"}, {text:"-o"}, {root:"out",suffix:"roadfolk"}
  ] else [
    {root:"usr",suffix:"bin/sh"}, {text:"-ec"},
    {text:"\"$1\" build settlers.main --release --frozen -o /tmp/settlers; /tmp/settlers --compare; cp -R target/settler-comparisons \"$2/\""},
    {text:"sheets"}, {root:"tool",suffix:"blood"}, {root:"out"}
  ] end),
  env: [
    {name:"HOME",value:{root:"home"}}, {name:"TMPDIR",value:{root:"tmp"}},
    {name:"BLOOD_PKG_CACHE",value:{root:"packages"}}, {name:"BLOOD_JOBS",value:{text:$jobs}},
    {name:"PATH",value:{text:"/usr/lib/llvm-22/bin:/usr/bin"}},
    {name:"BLOOD_CC",value:{text:"/usr/lib/llvm-22/bin/clang"}},
    {name:"BLOOD_LD",value:{text:"/usr/lib/llvm-22/bin/ld.lld"}}
  ],
  network: "off"
}
