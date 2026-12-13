/- Local task admission and lifetime, independent of the wire service ID.
   An epoch names one watch channel. Only the owner can create the next channel.
   The host serializes events and finishes draining before processing another. -/
namespace Quilt

inductive Phase where
  | active | paused
  deriving DecidableEq

inductive Event where
  | pause | resume | available | full
  deriving DecidableEq

structure State where
  phase : Phase
  epoch : Nat

def step (s : State) (e : Event) : State :=
  match s.phase, e with
  | .active, .pause => ⟨.paused, s.epoch + 1⟩
  | .paused, .resume => ⟨.active, s.epoch⟩
  | _, _ => s

-- An admission starts a pending handshake. It does not authorize a backend dial.
def admit (s : State) (e : Event) : Option Nat :=
  match s.phase, e with
  | .active, .available => some s.epoch
  | _, _ => none

def live (s : State) (token : Nat) : Prop :=
  s.phase = .active ∧ s.epoch = token

def run (s : State) : List Event → State
  | [] => s
  | e :: es => run (step s e) es

theorem exact_admission (s : State) (e : Event) (token : Nat) :
    admit s e = some token ↔ live s token ∧ e = .available := by
  cases s with
  | mk phase epoch => cases phase <;> cases e <;> simp [admit, live]

theorem step_monotone (s : State) (e : Event) :
    s.epoch ≤ (step s e).epoch := by
  cases s with
  | mk phase epoch => cases phase <;> cases e <;> simp [step]

theorem run_monotone (s : State) (events : List Event) :
    s.epoch ≤ (run s events).epoch := by
  induction events generalizing s with
  | nil => exact Nat.le_refl _
  | cons e es ih => exact Nat.le_trans (step_monotone s e) (ih (step s e))

-- Even after arbitrarily many pauses, resumes and admission attempts.
theorem withdrawal_is_permanent (s : State) (token : Nat) (h : live s token)
    (events : List Event) : ¬ live (run (step s .pause) events) token := by
  have inc : token < (step s .pause).epoch := by
    simp [step, h.1, h.2]
  have lt := Nat.lt_of_lt_of_le inc (run_monotone _ events)
  exact fun later => (Nat.ne_of_lt lt) later.2.symm

theorem paused_without_resume (s : State) (h : s.phase = .paused)
    (events : List Event) (noResume : Event.resume ∉ events) :
    run s events = s := by
  induction events with
  | nil => rfl
  | cons e es ih =>
    simp only [List.mem_cons, not_or] at noResume
    have same : step s e = s := by
      cases e <;> simp_all [step]
    exact (congrArg (fun t => run t es) same).trans (ih noResume.2)

theorem resume_allows_fresh_task (n : Nat) :
    admit (step (step ⟨.active, n⟩ .pause) .resume) .available = some (n + 1) := by
  rfl

-- The finite observations below are compared with actual Rust watch receivers.
def phaseName : Phase → String
  | .active => "active"
  | .paused => "paused"

def eventName : Event → String
  | .pause => "pause"
  | .resume => "resume"
  | .available => "available"
  | .full => "full"

def row (phase : Phase) (e : Event) : String :=
  let start : State := ⟨.active, 0⟩
  let s := if phase = .paused then step start .pause else start
  let next := step s e
  letI : Decidable (live next start.epoch) := by unfold live; infer_instance
  let lifetime := if live next start.epoch then "live" else "dead"
  let outcome := if (admit s e).isSome then "admit" else "none"
  s!"{phaseName phase} {eventName e} {phaseName next.phase} {lifetime} {outcome}"

end Quilt

def main : IO Unit := do
  for phase in [Quilt.Phase.active, .paused] do
    for event in [Quilt.Event.pause, .resume, .available, .full] do
      IO.println (Quilt.row phase event)

-- Keep proof dependencies reviewable. A new assumption changes these checks.
/-- info: 'Quilt.exact_admission' depends on axioms: [propext] -/
#guard_msgs in
#print axioms Quilt.exact_admission
/-- info: 'Quilt.withdrawal_is_permanent' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms Quilt.withdrawal_is_permanent
/-- info: 'Quilt.paused_without_resume' depends on axioms: [propext] -/
#guard_msgs in
#print axioms Quilt.paused_without_resume
/-- info: 'Quilt.resume_allows_fresh_task' depends on axioms: [propext] -/
#guard_msgs in
#print axioms Quilt.resume_allows_fresh_task
