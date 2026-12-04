import Mathlib
import PEqualNP.Defs

theorem refute_L_meta_17721 :
    ¬ (∀ (x1 : PEqualNP.CircuitLowerBounds.Circuit),
      (∀ x2 ∈ x1.gates, x2.op = PEqualNP.CircuitLowerBounds.GateOp.and ∨
        x2.op = PEqualNP.CircuitLowerBounds.GateOp.or) →
      ∀ (x3 x4 : List Bool),
      (∀ (x5 : ℕ), x3.getD x5 Bool.false = Bool.true → x4.getD x5 Bool.false = Bool.true) →
      x1.eval x3 = Bool.true → x1.eval x4 = Bool.true) := by
  intro h
  have h1 := h ⟨[⟨PEqualNP.CircuitLowerBounds.GateOp.and, []⟩], 0⟩
    (by intro g hg; simp only [List.mem_singleton] at hg; subst hg; left; rfl)
    [] [Bool.false]
    (by intro i hi; cases i <;> simp at hi)
    (by decide)
  exact Bool.noConfusion (h1.symm.trans (by decide : (PEqualNP.CircuitLowerBounds.Circuit.mk [⟨PEqualNP.CircuitLowerBounds.GateOp.and, []⟩] 0).eval [Bool.false] = Bool.false))
