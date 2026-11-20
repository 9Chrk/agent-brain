;; Plugin d'exemple Vault Keeper : « a␠␠␠b␠␠\n » → « a␠b\n ». Écrit la sortie après l'entrée.
(module
  (memory (export "memory") 1)
  (global $heap (mut i32) (i32.const 1024))
  (func $alloc (export "vk_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $n)))
    (block $ok
      (loop $grow
        (br_if $ok (i32.le_u (global.get $heap) (i32.mul (memory.size) (i32.const 65536))))
        (drop (memory.grow (i32.const 1)))
        (br $grow)))
    (local.get $p))
  (func (export "vk_process") (param $ptr i32) (param $len i32) (result i64)
    (local $out i32) (local $o i32) (local $i i32) (local $c i32) (local $pending i32)
    (local.set $out (call $alloc (local.get $len)))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (local.set $c (i32.load8_u (i32.add (local.get $ptr) (local.get $i))))
        (if (i32.eq (local.get $c) (i32.const 32))
          (then (local.set $pending (i32.const 1)))
          (else
            ;; un espace en attente n'est écrit que s'il n'est pas suivi d'un saut de ligne
            (if (i32.and (local.get $pending) (i32.ne (local.get $c) (i32.const 10)))
              (then
                (i32.store8 (i32.add (local.get $out) (local.get $o)) (i32.const 32))
                (local.set $o (i32.add (local.get $o) (i32.const 1)))))
            (local.set $pending (i32.const 0))
            (i32.store8 (i32.add (local.get $out) (local.get $o)) (local.get $c))
            (local.set $o (i32.add (local.get $o) (i32.const 1)))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))
    (i64.or (i64.shl (i64.extend_i32_u (local.get $out)) (i64.const 32)) (i64.extend_i32_u (local.get $o)))))
