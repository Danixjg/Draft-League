//! Learns weights from choices: how much each reason counts when someone picks one
//! champion of many. A conditional logit, fitted with Newton's method, which needs no
//! settings and always gives the same answer.

/// One decision: the reasons for each open option, and the option that was taken.
pub(crate) struct Choice<const K: usize> {
    pub options: Vec<[f32; K]>,
    pub taken: usize,
}

/// Keeps a weight near 0 when the choices say nothing about it.
const RIDGE: f64 = 1e-3;
const STEPS: usize = 60;

/// How likely each option is, when an option's log odds are `values`.
pub(crate) fn odds(values: &[f32]) -> Vec<f32> {
    let top = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut out: Vec<f32> = values.iter().map(|v| (v - top).exp()).collect();
    let all: f32 = out.iter().sum();
    out.iter_mut().for_each(|x| *x /= all);
    out
}

pub(crate) fn value<const K: usize>(weights: &[f32; K], reasons: &[f32; K]) -> f32 {
    weights.iter().zip(reasons).map(|(w, x)| w * x).sum()
}

/// How well some weights explain the choices, and how that changes around them.
struct Fit<const K: usize> {
    /// Log likelihood per choice, less a little for large weights.
    likelihood: f64,
    slope: [f64; K],
    /// Minus the second derivative.
    curve: [[f64; K]; K],
}

impl<const K: usize> Fit<K> {
    fn of(weights: &[f32; K], choices: &[Choice<K>]) -> Self {
        let square: f64 = weights.iter().map(|w| f64::from(*w).powi(2)).sum();
        let mut fit = Self {
            likelihood: -RIDGE / 2.0 * square,
            slope: weights.map(|w| -RIDGE * f64::from(w)),
            curve: std::array::from_fn(|i| {
                std::array::from_fn(|j| if i == j { RIDGE } else { 0.0 })
            }),
        };
        let n = choices.len() as f64;
        for c in choices {
            let values: Vec<f32> = c.options.iter().map(|x| value(weights, x)).collect();
            let odds = odds(&values);
            let mut mean = [0.0f64; K];
            let mut square = [[0.0f64; K]; K];
            for (x, p) in c.options.iter().zip(&odds) {
                let x = x.map(f64::from);
                for i in 0..K {
                    let px = f64::from(*p) * x[i];
                    mean[i] += px;
                    for j in 0..K {
                        square[i][j] += px * x[j];
                    }
                }
            }
            fit.likelihood += f64::from(odds[c.taken]).max(f64::MIN_POSITIVE).ln() / n;
            for i in 0..K {
                fit.slope[i] += (f64::from(c.options[c.taken][i]) - mean[i]) / n;
                for j in 0..K {
                    fit.curve[i][j] += (square[i][j] - mean[i] * mean[j]) / n;
                }
            }
        }
        fit
    }
}

/// The weights that make the taken options most likely; `None` without choices.
pub(crate) fn fit<const K: usize>(choices: &[Choice<K>]) -> Option<[f32; K]> {
    if choices.is_empty() {
        return None;
    }
    let mut weights = [0.0f32; K];
    let mut best = Fit::of(&weights, choices);
    let mut step = solve(best.curve, best.slope);
    for _ in 0..STEPS {
        if step.iter().all(|s| s.abs() < 1e-5) {
            break;
        }
        let next = std::array::from_fn(|i| weights[i] + step[i] as f32);
        let fit = Fit::of(&next, choices);
        if fit.likelihood > best.likelihood {
            weights = next;
            best = fit;
            step = solve(best.curve, best.slope);
        } else {
            // Too far.
            step = step.map(|s| s / 2.0);
        }
    }
    Some(weights)
}

/// `x` with `a·x = b`, for the symmetric positive `a` above: elimination needs no pivoting.
fn solve<const K: usize>(mut a: [[f64; K]; K], mut b: [f64; K]) -> [f64; K] {
    for i in 0..K {
        let row = a[i];
        for j in i + 1..K {
            let f = a[j][i] / row[i];
            for (x, y) in a[j].iter_mut().zip(row) {
                *x -= f * y;
            }
            b[j] -= f * b[i];
        }
    }
    for i in (0..K).rev() {
        let known: f64 = (i + 1..K).map(|k| a[i][k] * b[k]).sum();
        b[i] = (b[i] - known) / a[i][i];
    }
    b
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_weights_the_choices_were_made_with() {
        let truth = [1.5f32, -0.7];
        let options = vec![[0.0, 0.0], [1.0, 0.5], [0.3, 2.0], [-1.0, 1.0]];
        let values: Vec<f32> = options.iter().map(|x| value(&truth, x)).collect();
        // Each option taken as often as those weights make it.
        let choices: Vec<Choice<2>> = odds(&values)
            .iter()
            .enumerate()
            .flat_map(|(taken, p)| std::iter::repeat_n(taken, (p * 20_000.0) as usize))
            .map(|taken| Choice {
                options: options.clone(),
                taken,
            })
            .collect();
        let found = fit(&choices).unwrap();
        for (found, truth) in found.iter().zip(truth) {
            assert!((found - truth).abs() < 0.03, "{found} for {truth}");
        }
    }

    #[test]
    fn many_poor_options_do_not_throw_it_off() {
        // Shares of a few played champions and a long tail of unplayed ones, as logarithms:
        // from weight 0, a full Newton step goes far too far.
        let shares: Vec<f32> = [0.3, 0.2, 0.1].into_iter().chain([1e-3; 150]).collect();
        let options: Vec<[f32; 1]> = shares.iter().map(|s| [s.ln()]).collect();
        let choices: Vec<Choice<1>> = [(0, 30), (1, 20), (2, 10)]
            .into_iter()
            .flat_map(|(taken, times)| std::iter::repeat_n(taken, times))
            .map(|taken| Choice {
                options: options.clone(),
                taken,
            })
            .collect();
        let [weight] = fit(&choices).unwrap();
        assert!((0.8..2.0).contains(&weight), "{weight}");
    }

    #[test]
    fn a_reason_that_never_differs_gets_no_weight() {
        let choice = |taken| Choice {
            options: vec![[1.0, 5.0], [0.0, 5.0]],
            taken,
        };
        let weights = fit(&[choice(0), choice(0), choice(1)]).unwrap();
        assert!(weights[0] > 0.0);
        assert!(weights[1].abs() < 1e-3);
        assert!(fit::<2>(&[]).is_none());
    }

    #[test]
    fn odds_add_up_to_one_even_for_extreme_values() {
        let p = odds(&[900.0, 899.0, -900.0]);
        assert!((p.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!(p[0] > p[1] && p[2] == 0.0);
    }
}
