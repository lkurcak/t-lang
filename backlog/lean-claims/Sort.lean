/-! `sort.t`, by hand. Each `while` is a recursive function, and `&mut [i64]` an array taken and
given back. -/

/-- The inner loop: the value at `j` sinks to its place. -/
def sink (a : Array Int) (j : Nat) (h : j < a.size) : Array Int :=
  if hj : j > 0 then
    if a[j - 1] ≤ a[j] then a
    else sink (a.swap (j - 1) j) (j - 1) (by simp; omega)
  else a

theorem size_sink (a : Array Int) (j : Nat) (h : j < a.size) : (sink a j h).size = a.size := by
  fun_induction sink <;> simp_all

/-- The outer loop. -/
def sortFrom (a : Array Int) (i : Nat) : Array Int :=
  if h : i < a.size then sortFrom (sink a i h) (i + 1) else a
termination_by a.size - i
decreasing_by simp [size_sink]; omega

def sort (a : Array Int) : Array Int := sortFrom a 0

#eval sort #[3, 1, 2, 9, -4, 1]

/-! ## The claims -/

/-- The first `n` values are in order. -/
def SortedTo (a : Array Int) (n : Nat) : Prop :=
  ∀ p q (_ : p < q) (_ : q < n) (_ : q < a.size), a[p] ≤ a[q]

def Sorted (a : Array Int) : Prop := SortedTo a a.size

/-! ## The proofs -/

/-- In order up to `n`, but for how the value at `j` compares with those before it. -/
def SortedBut (a : Array Int) (n j : Nat) : Prop :=
  ∀ p q (_ : p < q) (_ : q < n) (_ : q < a.size), q ≠ j → a[p] ≤ a[q]

theorem sink_sorted (a : Array Int) (j : Nat) (h : j < a.size) (n : Nat)
    (hb : SortedBut a n j) : SortedTo (sink a j h) n := by
  fun_induction sink with
  | case1 a j h hj hle =>
    intro p q hpq hq hs
    by_cases hqj : q = j
    · subst hqj
      by_cases hp : p = q - 1
      · subst hp; exact hle
      · have := hb p (q - 1) (by omega) (by omega) (by omega) (by omega)
        omega
    · exact hb p q hpq hq hs hqj
  | case2 a j h hj hgt ih =>
    apply ih
    intro p q hpq hq hs hne
    simp only [Array.size_swap] at hs
    have h1 := hb p q hpq hq hs
    have h2 := hb p (j - 1)
    have h3 := hb (j - 1) q
    have h4 := hb j q
    grind
  | case3 a j h hj =>
    intro p q hpq hq hs
    exact hb p q hpq hq hs (by omega)

theorem sortFrom_sorted (a : Array Int) (i : Nat) (hs : SortedTo a i) : Sorted (sortFrom a i) := by
  fun_induction sortFrom with
  | case1 a i h ih =>
    apply ih
    apply sink_sorted
    intro p q hpq hq hs' hne
    exact hs p q hpq (by omega) hs'
  | case2 a i h =>
    intro p q hpq hq hs'
    exact hs p q hpq (by omega) hs'

theorem sink_perm (a : Array Int) (j : Nat) (h : j < a.size) : (sink a j h).Perm a := by
  fun_induction sink with
  | case2 a j h hj hgt ih => exact ih.trans (Array.swap_perm ..)
  | _ => exact .refl _

theorem sortFrom_perm (a : Array Int) (i : Nat) : (sortFrom a i).Perm a := by
  fun_induction sortFrom with
  | case1 a i h ih => exact ih.trans (sink_perm ..)
  | case2 => exact .refl _

/-- What `sort` gives is in order, and has the values it was given, each as often. -/
theorem sort_correct (a : Array Int) : Sorted (sort a) ∧ (sort a).Perm a :=
  ⟨sortFrom_sorted a 0 (by intro p q _ hq; omega), sortFrom_perm a 0⟩

#print axioms sort_correct
