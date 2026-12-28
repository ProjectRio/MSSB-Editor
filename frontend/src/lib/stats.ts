// The stats of a character: what each is called, and what it can be.

// [field on the row, short heading, plain label]. class_name shows the class name and is saved as character_class.
export const COLS: [string, string, string][] = [
  ['class_name', 'class', 'Class'], ['captain', 'capt.', 'Team captain'],
  ['batting_bar', 'bat', 'Batting bar (menus, 0 to 10)'], ['pitching_bar', 'pitch', 'Pitching bar (menus, 0 to 10)'],
  ['running_bar', 'run', 'Running bar (menus, 0 to 10)'], ['fielding_bar', 'field', 'Fielding bar (menus, 0 to 10)'],
  ['slap_contact', 'slap ct', 'Slap hit contact size'], ['charge_contact', 'chg ct', 'Charge hit contact size'],
  ['slap_power', 'slap pw', 'Slap hit power'], ['charge_power', 'chg pw', 'Charge hit power'], ['bunting_contact', 'bunt', 'Bunting contact size'],
  ['trajectory_push_pull', 'push', 'Hit direction'], ['trajectory_high_low', 'high', 'Hit height'],
  ['speed', 'speed', 'Running speed'], ['throwing_arm', 'arm', 'Throwing arm strength'], ['weight', 'wt', 'Weight'],
  ['curve_ball_speed', 'curve spd', 'Curve ball speed'], ['fast_ball_speed', 'fast spd', 'Fast ball speed'],
  ['cursed_ball', 'cursed', 'Cursed ball'], ['curve', 'curve', 'Curve'], ['curve_control', 'ctrl', 'Curve control'],
  ['batting_stance', 'bats', 'Bats'], ['fielding_arm', 'throws', 'Throws'],
  ['captain_star_hit_pitch', 'capt★', 'Captain star hit or pitch'], ['star_swing', '★swing', 'Star swing'], ['star_pitch', '★pitch', 'Star pitch'],
]
export const CLASSES = ['balance', 'power', 'speed', 'technique']
// Stats that are a choice, saved as its place in the list. The decomp's enums have the same order,
// except for the star pitches: their names are from what the pitching code does with 1, 2 and 3.
export const CHOICES: Record<string, string[]> = {
  captain: ['No', 'Yes'], batting_stance: ['Right', 'Left'], fielding_arm: ['Right', 'Left'],
  trajectory_push_pull: ['Neutral', 'Pull', 'Push'], trajectory_high_low: ['Level', 'High', 'Low'],
  captain_star_hit_pitch: ['None', 'Mario', 'Luigi', 'Wario', 'Waluigi', 'Donkey Kong', 'Diddy Kong', 'Bowser', 'Bowser Jr.', 'Yoshi', 'Birdo', 'Peach', 'Daisy'],
  star_swing: ['None', 'Pop fly', 'Grounder', 'Line drive'], star_pitch: ['None', 'Breaking ball', 'Fastball', 'Change-up'],
}
export const BARS = new Set(['batting_bar', 'pitching_bar', 'running_bar', 'fielding_bar'])
export const apiField = (k: string) => k === 'class_name' ? 'character_class' : k
export const PLAIN: Record<string, string> = Object.fromEntries(COLS.map(([k, , p]) => [apiField(k), p]))
export const mostOf = (f: string) => f === 'character_class' ? 3 : BARS.has(f) ? 10 : f === 'fielding_flags' ? 65535 : 255
/** 90 and up is good chemistry, 20 and down is bad. */
export const chem = (v: number) => v >= 90 ? 'good' : v <= 20 ? 'bad' : ''

/** The stats of each item in the list of a character's page. */
export const ITEMS: Record<string, string[]> = {
  general: ['character_class', 'weight', 'captain', 'batting_bar', 'pitching_bar', 'running_bar', 'fielding_bar'],
  batting: ['batting_stance', 'slap_contact', 'charge_contact', 'slap_power', 'charge_power', 'bunting_contact', 'trajectory_push_pull', 'trajectory_high_low'],
  pitching: ['curve_ball_speed', 'fast_ball_speed', 'cursed_ball', 'curve', 'curve_control'],
  fielding: ['fielding_arm', 'throwing_arm', 'speed'],
  star: ['captain_star_hit_pitch', 'star_swing', 'star_pitch'],
}
