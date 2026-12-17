export function isCommandError<CommandError extends string>(
  commandFailure: unknown,
  errorMessages: Record<CommandError, string>,
): commandFailure is CommandError {
  return typeof commandFailure === "string" && Object.hasOwn(errorMessages, commandFailure);
}

export function commandFailureMessage<CommandError extends string>(
  commandFailure: unknown,
  errorMessages: Record<CommandError, string>,
  unknownFailureMessage: string,
): string {
  if (isCommandError(commandFailure, errorMessages)) {
    return errorMessages[commandFailure];
  }
  console.error(unknownFailureMessage, commandFailure);
  return unknownFailureMessage;
}
