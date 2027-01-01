/** The class that colours the word for a result; none while it isn't known. */
export const resultClass = (won: boolean | null) => (won === null ? undefined : won ? 'result-won' : 'result-lost')
