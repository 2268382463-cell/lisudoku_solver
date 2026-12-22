use crate::solver::logical::logical_solver::LogicalSolver;
use crate::solver::logical::techniques::{TechniqueDefinition, TechniqueKind, TechniquePhase};
use crate::solver::types::{CandidateGrid, CandidateSet};
use crate::types::{Area, CellPosition, Grid, SolutionStep};

#[derive(Clone, Debug)]
pub(crate) struct TopBottomCandidateUpdate {
  // True if we only want to check the validity of the constraint
  checker_mode: bool,
}

impl TechniqueDefinition for TopBottomCandidateUpdate {
  fn kind(&self) -> TechniqueKind { TechniqueKind::TopBottomCandidateUpdate }

  fn phase(&self) -> TechniquePhase { TechniquePhase::CandidateValidity }

  fn run(&self, solver: &LogicalSolver) -> Vec<SolutionStep> {
    // Do not run in "technique" mode when not candidates active because
    // we can't apply it to remove candidates
    if (!solver.state.candidates_active && !self.checker_mode) || solver.state.puzzle.top_bottom().is_none() {
      return vec![]
    }

    let candidates = solver.state.compute_all_cell_candidates();

    let (_, steps) = self.run_with_data(solver.state.grid(), &candidates);
    steps
  }
}

impl TopBottomCandidateUpdate {
  pub(crate) fn new(checker_mode: bool) -> TopBottomCandidateUpdate {
    TopBottomCandidateUpdate { checker_mode }
  }

  pub(crate) fn run_with_data(&self, grid: &Grid, candidates: &CandidateGrid) -> (bool, Vec<SolutionStep>) {
    let res = self.check_paths(true, grid, candidates);
    if !res.0 || !res.1.is_empty() {
      return res
    }

    let res = self.check_paths(false, grid, candidates);
    if !res.0 || !res.1.is_empty() {
      return res
    }

    (true, vec![])
  }

  fn check_paths(&self, ascending: bool, grid: &Grid, candidates: &CandidateGrid) -> (bool, Vec<SolutionStep>) {
    let row_count = grid.len();
    let row_at = |index: usize| if ascending { index } else { row_count - 1 - index };

    let next_givens_set = self.row_cells_with_given_value_set(row_at(0), 1, grid);
    if next_givens_set.len() > 1 {
      return (false, vec![])
    }
    let mut next_is_givens = next_givens_set.len() == 1;
    let mut next_set = if next_is_givens {
      next_givens_set
    } else {
      self.row_cells_with_candidate_value_set(row_at(0), 1, grid, candidates)
    };

    for index in 0..row_count-1 {
      let row = row_at(index);
      let next_row = row_at(index + 1);
      let value = index as u32 + 1;
      let next_value = value + 1;

      let crt_set = next_set;
      let crt_is_givens = next_is_givens;

      let next_givens_set = self.row_cells_with_given_value_set(next_row, next_value, grid);
      if next_givens_set.len() > 1 {
        return (false, vec![])
      }
      next_is_givens = next_givens_set.len() == 1;
      next_set = if next_is_givens {
        next_givens_set
      } else {
        self.row_cells_with_candidate_value_set(next_row, next_value, grid, candidates)
      };

      // We eliminate positions in next row that can't be reached from current row
      let extra_set = Self::non_adjacent_cells_set(&next_set, &crt_set);
      if !extra_set.is_empty() {
        let valid = extra_set != next_set;
        // In "checker" mode only fail if all cells are extra (all row candidates would get removed)
        if !self.checker_mode || !valid {
          return (
            valid,
            if next_is_givens { vec![] } else { self.map_extra_set_to_step(extra_set, next_row, next_value, row) },
          )
        }
      }

      // We eliminate positions in current row that can't advance to the next row
      let extra_set = Self::non_adjacent_cells_set(&crt_set, &next_set);
      if !extra_set.is_empty() {
        let valid = extra_set != crt_set;
        // In "checker" mode only fail if all cells are extra (all row candidates would get removed)
        if !self.checker_mode || !valid {
          return (
            valid,
            if crt_is_givens { vec![] } else { self.map_extra_set_to_step(extra_set, row, value, next_row) },
          )
        }
      }
    }

    (true, vec![])
  }

  fn row_cells_with_given_value_set(&self, row: usize, value: u32, grid: &Grid) -> CandidateSet {
    CandidateSet::from_iter(
      (0u32..grid.len() as u32)
        .filter(|&col| grid[row][col as usize] == value)
        .into_iter()
    )
  }

  fn row_cells_with_candidate_value_set(&self, row: usize, value: u32, grid: &Grid, candidates: &CandidateGrid) -> CandidateSet {
    CandidateSet::from_iter(
      (0u32..grid.len() as u32)
        .filter(|&col| grid[row][col as usize] == 0 && candidates[row][col as usize].contains(&value))
        .into_iter()
    )
  }

  /// Returns cells from cells_1 that do not have a neighbour in cells_2
  fn non_adjacent_cells_set(cells_1: &CandidateSet, cells_2: &CandidateSet) -> CandidateSet {
    let cells_1_mask = cells_1.to_bitmask();
    let cells_2_mask = cells_2.to_bitmask();
    CandidateSet::from_bitmask(
      (cells_1_mask & !((cells_2_mask << 1) | cells_2_mask | (cells_2_mask >> 1))) as u16
    )
  }

  fn map_extra_set_to_step(&self, extra_set: CandidateSet, row: usize, value: u32, other_row: usize) -> Vec<SolutionStep> {
    let extra_cells: Vec<CellPosition> = extra_set.into_iter().map(|col| CellPosition::new(row, col as usize)).collect();
    vec![
      self.build_simple_solution_step(
        vec![ value ],
        vec![ Area::Row(row), Area::Row(other_row) ],
        extra_cells,
      )
    ]
  }
}
