//! ```text
//! 責務: [calculation: CSVの外でpure calculation bindingとderived resultを管理する]
//! 処理: [1: bindingと結果の型を公開する 2: dependency graphを評価するengineを公開する]
//! 補足: [このmoduleはCSVを変更せず、式は固定された副作用なしASTだけで表現する]
//! ```
mod engine;
mod expression;
mod follow;
mod graph;
mod indexes;
mod materialize;
mod recalculation;
mod structure;
mod types;

pub use engine::CalculationEngine;
pub use expression::aggregate_texts;
pub(in crate::process) use follow::CalculationFollow;
pub use materialize::{CalculationMaterialization, CalculationMaterializationError};
pub use structure::{StructureEdit, StructureEditReport};
pub use types::{
    AggregateFunction, CalculationBinding, CalculationBindingId, CalculationCellReference,
    CalculationDependencySnapshot, CalculationError, CalculationExpression, CalculationFailure,
    CalculationOperator, CalculationRangeReference, CalculationRecalculationReport,
    CalculationResult, CalculationStatus, CalculationTarget, CalculationTrigger, CalculationValue,
    ConditionalAggregateFunction, MAX_RANGE_CELLS, PureCalculationFunction, comparison_from_symbol,
    comparison_symbol,
};

#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_materialize;

#[cfg(test)]
mod tests;
