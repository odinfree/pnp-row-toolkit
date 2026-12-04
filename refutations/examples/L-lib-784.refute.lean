import Mathlib
import PEqualNP.Defs

theorem refute_L_lib_784 : ¬ (
let F := ZMod 2
∀ (K : Type) [Field K] [Algebra F K] (g : ℕ)
    (u : Fin g → K) (f : Fin g → (K →ₗ[F] F)) (w : K), w ≠ 0 →
  (∃ (S : Finset (Fin g)) (x : K), x ≠ 0 ∧
    x = w * ∑ i ∈ S, (f i x) • u i) ↔
  ∃ (l : ℕ) (hl : 0 < l) (p : Fin l ↪ Fin g),
    ∀ j : Fin l, f (p j) (w * u (p ⟨(j.val+1) % l, Nat.mod_lt _ hl⟩)) ≠ 0
) := by
  intro h
  have h0 := (h (ZMod 2) 0 Fin.elim0 Fin.elim0 0).mp (fun hne => absurd rfl hne)
  rcases h0 with ⟨l, hl, p, _⟩
  exact Fin.elim0 (p ⟨0, hl⟩)
