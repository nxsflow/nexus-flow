//! The store's clock (NXS-398): the wall clock, the moments of a wait's deadline, and the sleep
//! between a wait's polls, behind one module so that the source can be swapped.

#[cfg(test)]
mod tests;
